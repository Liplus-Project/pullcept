// The verified release script (ci-cd R-5, #734), run against a fake `gh`: no
// request reaches GitHub. Each test names what the release does or refuses.
//
// Run: npm run sidecar:test
import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { cleanup, release, ReleaseError } from "../../scripts/release-verified.mjs";

const REPO = "owner/pullcept";
const COMMIT = "0123456789abcdef0123456789abcdef01234567";
const NSIS = Buffer.from("nsis installer bytes");
const MSI_EN = Buffer.from("english msi installer bytes");
const MSI_JA = Buffer.from("japanese msi installer bytes");
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
const OTHER = "fedcba9876543210fedcba9876543210fedcba98";
const NSIS_NAME = "pullcept_0.1.7_x64-setup.exe";
const MSI_EN_NAME = "pullcept_0.1.7_x64_en-US.msi";
const MSI_JA_NAME = "pullcept_0.1.7_x64_ja-JP.msi";
const FILES = { [`nsis/${NSIS_NAME}`]: NSIS, [`msi/${MSI_EN_NAME}`]: MSI_EN, [`msi/${MSI_JA_NAME}`]: MSI_JA };
const CI_YML = ".github/workflows/ci.yml";
const CD_YML = ".github/workflows/cd.yml";
const WORKFLOWS = { [CI_YML]: "c1", [CD_YML]: "d1" };
const without = (path) => Object.fromEntries(Object.entries(FILES).filter(([key]) => key !== path));

/** An acceptance result comment body in the documented format (ci-cd R-8). */
const recordBody = (over = {}) => {
  const f = { commit: COMMIT, nsis: `${NSIS_NAME} ${hash(NSIS)}`, "msi-en-US": `${MSI_EN_NAME} sha256:${hash(MSI_EN).toUpperCase()}`, "msi-ja-JP": `${MSI_JA_NAME} ${hash(MSI_JA)}`, verdict: "passed", ...over };
  return ["実機確認の結果", ...Object.entries(f).filter(([, v]) => v !== undefined).map(([k, v]) => `${k}: ${v}`), "", "— Claude Lin"].join("\r\n");
};

/**
 * A fake `gh` over a made-up repository. `state` shapes what it answers; every
 * call is recorded as its argument list.
 */
function fakeComment() {
  return { body: recordBody(), author_association: "MEMBER", issue_url: `https://api.github.com/repos/${REPO}/issues/700`, html_url: `https://github.com/${REPO}/issues/700#issuecomment-99` };
}

function fakeGh(state = {}) {
  const calls = [];
  const s = {
    comment: fakeComment(),
    issue: { number: 700, labels: [{ name: "acceptance" }, { name: "ready" }], body: `## 候補\ncandidate: ${COMMIT}\n\n- [ ] item` },
    tags: [],
    releases: [],
    runs: [{ id: 42, head_sha: COMMIT, event: "push", head_branch: "main", conclusion: "success", html_url: "https://example.test/run/42" }],
    artifacts: [{ name: `pullcept-installers-${COMMIT}`, expired: false }],
    files: FILES,
    candidateWorkflows: WORKFLOWS,
    defaultWorkflows: WORKFLOWS,
    treeTruncated: false,
    failUpload: false,
    ...state,
  };
  const gh = (args) => {
    calls.push(args);
    const [cmd, ...rest] = args;
    if (cmd === "run" && rest[0] === "download") {
      const dir = rest[rest.indexOf("-D") + 1];
      for (const [path, bytes] of Object.entries(s.files)) {
        mkdirSync(join(dir, path, ".."), { recursive: true });
        writeFileSync(join(dir, path), bytes);
      }
      return "";
    }
    const method = rest.includes("--method") ? rest[rest.indexOf("--method") + 1] : "GET";
    const url = rest.find((arg) => arg.startsWith("repos/") || arg.startsWith("https://"));
    if (method === "GET" && url === `repos/${REPO}/issues/comments/99`) {
      if (!s.comment) throw new Error("HTTP 404: Not Found");
      return JSON.stringify(s.comment);
    }
    if (method === "GET" && url === `repos/${REPO}/issues/700`) return JSON.stringify(s.issue);
    if (method === "GET" && url === `repos/${REPO}`) return JSON.stringify({ default_branch: "trunk" });
    if (method === "GET" && url.includes("/git/trees/")) {
      const ref = url.match(/\/git\/trees\/([^?]+)\?recursive=1$/)?.[1];
      assert.ok([COMMIT, "trunk"].includes(ref), "the workflow files are read at the recorded commit and the default branch");
      // A file outside .github/workflows/ always differs: it must not count.
      const tree = [
        { path: ".github/workflows", type: "tree", sha: `tree-${ref}` },
        { path: "README.md", type: "blob", sha: `readme-${ref}` },
        ...Object.entries(ref === COMMIT ? s.candidateWorkflows : s.defaultWorkflows).map(([path, sha]) => ({ path, type: "blob", sha })),
      ];
      return JSON.stringify({ tree, truncated: s.treeTruncated });
    }
    if (method === "GET" && url.includes("/git/matching-refs/tags/")) return JSON.stringify(s.tags.map((tag) => ({ ref: `refs/tags/${tag}` })));
    if (method === "GET" && url.startsWith(`repos/${REPO}/releases?`)) return s.releases.join("\n");
    if (method === "GET" && url.includes("/actions/workflows/ci.yml/runs?")) return JSON.stringify({ workflow_runs: s.runs });
    if (method === "GET" && url.includes("/artifacts?name=")) return JSON.stringify({ artifacts: s.artifacts });
    if (method === "POST" && url === `repos/${REPO}/releases`) return JSON.stringify({ id: 7, draft: true });
    if (method === "POST" && url.startsWith("https://uploads.github.com/")) {
      if (s.failUpload) throw new Error("upload failed");
      const path = rest[rest.indexOf("--input") + 1];
      return JSON.stringify({ digest: `sha256:${hash(readFileSync(path))}` });
    }
    if (method === "PATCH") return JSON.stringify({ id: 7, draft: false, html_url: "https://example.test/release" });
    if (method === "GET" && url === `repos/${REPO}/releases/7`) return `${s.stillDraft ?? true}\n`;
    if (method === "DELETE") return "";
    throw new Error(`unexpected gh call: ${args.join(" ")}`);
  };
  return { gh, calls };
}

const kinds = (calls) =>
  calls.map(([cmd, ...rest]) => {
    if (cmd === "run") return "download";
    const method = rest.includes("--method") ? rest[rest.indexOf("--method") + 1] : "GET";
    if (method === "POST" && rest.includes(`repos/${REPO}/releases`)) return "draft";
    if (method === "POST") return "upload";
    if (method === "PATCH") return "publish";
    if (method === "DELETE") return "delete";
    return "read";
  });

function withDir(fn) {
  const dir = mkdtempSync(join(tmpdir(), "release-verified-"));
  try {
    return fn(dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

const inputs = (over = {}) => ({ tag: "v0.1.7", record: `https://github.com/${REPO}/issues/700#issuecomment-99`, summary: "概要", ...over });

test("release: matching installers are attached to a draft, and the draft is published as Latest only after all three", () => {
  withDir((workDir) => {
    const { gh, calls } = fakeGh();
    const published = release({ gh, repo: REPO, workDir, log: () => {}, ...inputs() });
    assert.equal(published.draft, false);
    assert.deepEqual(kinds(calls), ["read", "read", "read", "read", "read", "read", "download", "read", "read", "read", "draft", "upload", "upload", "upload", "publish"]);
    const attached = calls.filter((args) => kinds([args])[0] === "upload").map((args) => new URL(args.find((arg) => arg.startsWith("https://"))).searchParams.get("name"));
    assert.deepEqual(attached, [NSIS_NAME, MSI_EN_NAME, MSI_JA_NAME]);
    const draft = calls.find((args) => kinds([args])[0] === "draft");
    for (const field of ["tag_name=v0.1.7", `target_commitish=${COMMIT}`, "body=概要"]) assert.ok(draft.includes(field), field);
    assert.ok(draft.includes("draft=true") && draft.includes("generate_release_notes=true"));
    const publish = calls.at(-1);
    assert.ok(publish.includes("draft=false") && publish.includes("make_latest=true"));
    assert.ok(calls.find((args) => args[0] === "run").includes(`pullcept-installers-${COMMIT}`), "the artifact of that commit");
    const runsQuery = calls.find((args) => args.some((arg) => arg.includes("/runs?")));
    assert.ok(runsQuery.some((arg) => arg.includes(`head_sha=${COMMIT}`) && arg.includes("event=push") && arg.includes("branch=main") && arg.includes("status=success")));
    assert.equal(existsSync(join(workDir, "release-draft-id")), false, "no draft marker is left");
  });
});

for (const [label, state, over, reason] of [
  ["the tag already exists", { tags: ["v0.1.7"] }, {}, /already exists/],
  ["a release or draft already carries the tag", { releases: ["v0.1.6", "v0.1.7"] }, {}, /already exists/],
  ["the record input is not a comment", {}, { record: "#700" }, /neither a comment URL nor a comment id/],
  ["the record is a comment of another repository", {}, { record: "https://github.com/other/repo/issues/700#issuecomment-99" }, /is in other\/repo/],
  ["the record comment is missing", { comment: null }, {}, /could not be read/],
  ["the record comment is by someone outside the repository", { comment: { ...fakeComment(), author_association: "NONE" } }, {}, /not written by a member/],
  ["the record comment is on another repository's issue", { comment: { ...fakeComment(), issue_url: "https://api.github.com/repos/other/repo/issues/700" } }, {}, /not on an issue of/],
  ["the record's issue is not labelled acceptance", { issue: { number: 700, labels: [{ name: "ready" }], body: `candidate: ${COMMIT}` } }, {}, /not labelled acceptance/],
  ["the issue names no current candidate", { issue: { number: 700, labels: [{ name: "acceptance" }], body: "no candidate here" } }, {}, /exactly one "candidate:/],
  ["the record is for an earlier candidate than the issue's current one", { issue: { number: 700, labels: [{ name: "acceptance" }], body: `candidate: ${OTHER}` } }, {}, /current candidate is fedcba/],
  ["the record lacks the English MSI's line", { comment: { ...fakeComment(), body: recordBody({ "msi-en-US": undefined }) } }, {}, /exactly one "msi-en-US:" line/],
  ["the record lacks the Japanese MSI's line", { comment: { ...fakeComment(), body: recordBody({ "msi-ja-JP": undefined }) } }, {}, /exactly one "msi-ja-JP:" line/],
  ["the record has the old single msi: line", { comment: { ...fakeComment(), body: recordBody({ "msi-en-US": undefined, "msi-ja-JP": undefined, msi: `${MSI_EN_NAME} ${hash(MSI_EN)}` }) } }, {}, /exactly one "msi-en-US:" line/],
  ["the record's verdict is not passed", { comment: { ...fakeComment(), body: recordBody({ verdict: "broken" }) } }, {}, /verdict is not "passed"/],
  ["the record's commit is malformed", { comment: { ...fakeComment(), body: recordBody({ commit: "0123456" }) } }, {}, /40-digit/],
  ["no successful push-to-main CI run exists for the commit", { runs: [] }, {}, /no successful CI run/],
  ["the run has no installers artifact", { artifacts: [] }, {}, /has no artifact/],
  ["the artifact has expired", { artifacts: [{ name: `pullcept-installers-${COMMIT}`, expired: true }] }, {}, /expired/],
  ["the NSIS setup is missing", { files: without(`nsis/${NSIS_NAME}`) }, {}, /must hold one each/],
  ["the English MSI is missing", { files: without(`msi/${MSI_EN_NAME}`) }, {}, /must hold one each/],
  ["the Japanese MSI is missing", { files: without(`msi/${MSI_JA_NAME}`) }, {}, /must hold one each/],
  ["the artifact holds an MSI of a third language", { files: { ...FILES, "msi/pullcept_0.1.7_x64_fr-FR.msi": MSI_EN } }, {}, /must hold one each/],
  ["an MSI of another language stands in for the Japanese one", { files: { ...without(`msi/${MSI_JA_NAME}`), "msi/pullcept_0.1.7_x64_fr-FR.msi": MSI_JA } }, {}, /must hold one each/],
  ["the record swaps the two MSIs", { comment: { ...fakeComment(), body: recordBody({ "msi-en-US": `${MSI_JA_NAME} ${hash(MSI_JA)}`, "msi-ja-JP": `${MSI_EN_NAME} ${hash(MSI_EN)}` }) } }, {}, /en-US MSI is .* the acceptance record names/],
  ["the record names another file than the artifact holds", { comment: { ...fakeComment(), body: recordBody({ nsis: `pullcept_0.1.7_x64-other.exe ${hash(NSIS)}` }) } }, {}, /the acceptance record names/],
  ["the NSIS SHA-256 does not match the record", { comment: { ...fakeComment(), body: recordBody({ nsis: `${NSIS_NAME} ${"f".repeat(64)}` }) } }, {}, /NSIS .* has SHA-256/],
  ["the English MSI's SHA-256 does not match the record", { comment: { ...fakeComment(), body: recordBody({ "msi-en-US": `${MSI_EN_NAME} ${"0".repeat(64)}` }) } }, {}, /en-US MSI .* has SHA-256/],
  ["the Japanese MSI's SHA-256 does not match the record", { comment: { ...fakeComment(), body: recordBody({ "msi-ja-JP": `${MSI_JA_NAME} ${"0".repeat(64)}` }) } }, {}, /ja-JP MSI .* has SHA-256/],
  ["a workflow file of the commit differs from the default branch", { candidateWorkflows: { ...WORKFLOWS, [CD_YML]: "d0" } }, {}, /differ from trunk .*cd\.yml/],
  ["the commit holds a workflow file the default branch lacks", { defaultWorkflows: { [CI_YML]: "c1" } }, {}, /not on it: \.github\/workflows\/cd\.yml/],
  ["the file list comes back incomplete", { treeTruncated: true }, {}, /came back incomplete/],
  ["the installers are of another version than the tag", {}, { tag: "v0.1.8" }, /not version 0\.1\.8/],
]) {
  test(`release: publishes nothing and creates no draft when ${label}`, () => {
    withDir((workDir) => {
      const { gh, calls } = fakeGh(state);
      assert.throws(() => release({ gh, repo: REPO, workDir, log: () => {}, ...inputs(over) }), (error) => error instanceof ReleaseError && reason.test(error.message));
      assert.deepEqual(kinds(calls).filter((kind) => kind !== "read" && kind !== "download"), [], "no draft, upload or publish");
    });
  });
}

test("release: a workflow file only the default branch has does not stop the release", () => {
  withDir((workDir) => {
    const { gh } = fakeGh({ defaultWorkflows: { ...WORKFLOWS, ".github/workflows/new.yml": "n1" } });
    assert.equal(release({ gh, repo: REPO, workDir, log: () => {}, ...inputs() }).draft, false);
  });
});

test("release: the workflow file failure names only the differing files and says how to go on", () => {
  withDir((workDir) => {
    const { gh } = fakeGh({ candidateWorkflows: { ...WORKFLOWS, [CD_YML]: "d0", ".github/workflows/old.yml": "o1" } });
    assert.throws(
      () => release({ gh, repo: REPO, workDir, log: () => {}, ...inputs() }),
      ({ message }) => /: \.github\/workflows\/cd\.yml, \.github\/workflows\/old\.yml\./.test(message) && !message.includes("ci.yml") && /newer commit of trunk as the candidate, run the real-device check again/.test(message),
    );
  });
});

test("release: a failed attach deletes the draft and publishes nothing", () => {
  withDir((workDir) => {
    const { gh, calls } = fakeGh({ failUpload: true });
    assert.throws(() => release({ gh, repo: REPO, workDir, log: () => {}, ...inputs() }), /upload failed/);
    const done = kinds(calls).filter((kind) => kind !== "read");
    assert.deepEqual(done, ["download", "draft", "upload", "delete"]);
    assert.equal(existsSync(join(workDir, "release-draft-id")), false);
  });
});

test("cleanup: deletes a draft a killed run left, and never a published release", () => {
  withDir((workDir) => {
    assert.equal(cleanup({ gh: fakeGh().gh, repo: REPO, workDir, log: () => {} }), false, "nothing to do without a marker");
    writeFileSync(join(workDir, "release-draft-id"), "7");
    const draft = fakeGh();
    assert.equal(cleanup({ gh: draft.gh, repo: REPO, workDir, log: () => {} }), true);
    assert.deepEqual(kinds(draft.calls), ["read", "delete"]);
    writeFileSync(join(workDir, "release-draft-id"), "7");
    const live = fakeGh({ stillDraft: false });
    assert.equal(cleanup({ gh: live.gh, repo: REPO, workDir, log: () => {} }), false);
    assert.deepEqual(kinds(live.calls), ["read"]);
  });
});
