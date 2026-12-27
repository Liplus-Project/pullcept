// Creates a release from the installers the candidate commit's main CI built and
// checked, after matching them against the acceptance result comment (#734): the
// commit and every SHA-256 are read from that comment, never taken as inputs.
// Nothing is built here, and nothing is published before every match. A commit
// whose workflow files GitHub would refuse a release for stops the run too (#788).
//
// The release is created as a draft, the installers are attached to it, and it is
// published as Latest only once all are attached. Any failure deletes the draft
// this run made and exits non-zero with the reason.
//
// Run by .github/workflows/cd.yml:
//   node scripts/release-verified.mjs           create, attach, publish
//   node scripts/release-verified.mjs cleanup   delete the draft a killed run left
// Inputs come from the environment: TAG, ACCEPTANCE_RECORD, SUMMARY,
// GITHUB_REPOSITORY, RUNNER_TEMP. `gh` reads GH_TOKEN itself.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";

/** The languages an MSI is built in, one file each (tauri.conf.json's bundle.windows.wix.language). */
export const MSI_LANGUAGES = ["en-US", "ja-JP"];

export class ReleaseError extends Error {}

const fail = (message) => {
  throw new ReleaseError(message);
};

/** Validates the dispatch inputs and returns them normalized. */
export function readInputs({ tag, record, summary }) {
  tag = String(tag ?? "").trim();
  if (!/^v\d+\.\d+\.\d+$/.test(tag)) fail(`the tag is not vMAJOR.MINOR.PATCH: "${tag}"`);
  record = String(record ?? "").trim();
  const url = record.match(/^https:\/\/github\.com\/([^/]+\/[^/]+)\/issues\/\d+#issuecomment-(\d+)$/);
  const commentId = url ? url[2] : /^\d+$/.test(record) ? record : fail(`the acceptance record is neither a comment URL nor a comment id: "${record}"`);
  summary = String(summary ?? "").trim();
  if (!summary) fail("the release summary is empty");
  return { tag, version: tag.slice(1), commentId, commentRepo: url?.[1], summary };
}

const RECORD_AUTHORS = ["OWNER", "MEMBER", "COLLABORATOR"];

/**
 * The acceptance result in a comment body: one line each of
 *   commit: <40-digit SHA>
 *   nsis: <file name> <SHA-256>
 *   msi-en-US: <file name> <SHA-256>
 *   msi-ja-JP: <file name> <SHA-256>
 *   verdict: passed
 * (docs/requirements/ci-cd.md R-8). A key missing or written twice fails.
 */
export function parseRecord(body) {
  const text = String(body ?? "").replace(/\r\n?/g, "\n");
  const field = (key) => {
    const hits = [...text.matchAll(new RegExp(`^${key}:[ \\t]*(.*?)[ \\t]*$`, "gm"))];
    if (hits.length !== 1) fail(`the acceptance record must have exactly one "${key}:" line (found ${hits.length})`);
    return hits[0][1];
  };
  const commit = field("commit").toLowerCase();
  if (!/^[0-9a-f]{40}$/.test(commit)) fail(`the record's commit is not a full 40-digit SHA: "${commit}"`);
  const file = (key) => {
    const match = field(key).match(/^(\S+)\s+(?:sha256:)?([0-9a-fA-F]{64})$/);
    if (!match) fail(`the record's "${key}:" line is not "<file name> <SHA-256>"`);
    return { name: match[1], sha256: match[2].toLowerCase() };
  };
  const nsis = file("nsis");
  const msi = Object.fromEntries(MSI_LANGUAGES.map((language) => [language, file(`msi-${language}`)]));
  if (field("verdict") !== "passed") fail(`the record's verdict is not "passed"`);
  return { commit, nsis, msi };
}

/**
 * Reads the acceptance result comment, checks it sits on an `acceptance` issue of
 * this repository, written by a member, for the candidate the issue body names now.
 */
export function readRecord(gh, repo, { commentId, commentRepo }) {
  if (commentRepo && commentRepo.toLowerCase() !== repo.toLowerCase()) fail(`the acceptance record is in ${commentRepo}, not ${repo}`);
  let comment;
  try {
    comment = JSON.parse(gh(["api", `repos/${repo}/issues/comments/${commentId}`]));
  } catch (error) {
    fail(`the acceptance record comment ${commentId} could not be read in ${repo}: ${error.message}`);
  }
  if (!RECORD_AUTHORS.includes(comment.author_association)) fail(`the acceptance record comment ${commentId} was not written by a member of the repository (${comment.author_association})`);
  const issueUrl = String(comment.issue_url ?? "");
  if (!issueUrl.toLowerCase().startsWith(`https://api.github.com/repos/${repo.toLowerCase()}/issues/`)) fail(`the acceptance record comment ${commentId} is not on an issue of ${repo}`);
  const issue = JSON.parse(gh(["api", issueUrl.replace(/^https:\/\/api\.github\.com\//, "")]));
  if (issue.pull_request) fail(`the acceptance record comment ${commentId} is on a pull request, not an issue`);
  if (!(issue.labels ?? []).some((label) => (label.name ?? label) === "acceptance")) fail(`issue #${issue.number}, which holds the acceptance record, is not labelled acceptance`);
  const parsed = parseRecord(comment.body);
  // The issue body names the current candidate; a pass recorded for an earlier one does not publish.
  const candidates = [...String(issue.body ?? "").replace(/\r\n?/g, "\n").matchAll(/^candidate:[ \t]*([0-9a-fA-F]{40})[ \t]*$/gm)];
  if (candidates.length !== 1) fail(`issue #${issue.number} must name the current candidate in exactly one "candidate: <40-digit SHA>" line (found ${candidates.length})`);
  const candidate = candidates[0][1].toLowerCase();
  if (parsed.commit !== candidate) fail(`the acceptance record is for ${parsed.commit}, but issue #${issue.number}'s current candidate is ${candidate}`);
  return { ...parsed, issue: issue.number, url: comment.html_url };
}

/** Every file under `dir`, recursively. */
function filesUnder(dir) {
  return readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => join(entry.parentPath ?? entry.path, entry.name));
}

const sha256 = (path) => createHash("sha256").update(readFileSync(path)).digest("hex");

/** The files under `.github/workflows/` at `ref`, as a map of path to blob SHA. */
function workflowFilesAt(gh, repo, ref) {
  const { tree, truncated } = JSON.parse(gh(["api", `repos/${repo}/git/trees/${ref}?recursive=1`]));
  if (truncated) fail(`the file list of ${repo} at ${ref} came back incomplete, so its workflow files cannot be compared`);
  return new Map(tree.filter((entry) => entry.type === "blob" && entry.path.startsWith(".github/workflows/")).map((entry) => [entry.path, entry.sha]));
}

/**
 * GitHub refuses GITHUB_TOKEN a release whose target commit adds or changes a file
 * under `.github/workflows/` compared with the default branch, answering only 404 or
 * "403 Resource not accessible by integration" (#788). Fails naming those files.
 * A file only the default branch has does not stop the release.
 */
export function checkWorkflows(gh, repo, commit) {
  const branch = JSON.parse(gh(["api", `repos/${repo}`])).default_branch;
  const candidate = workflowFilesAt(gh, repo, commit);
  const current = workflowFilesAt(gh, repo, branch);
  const differing = [...candidate].filter(([path, sha]) => current.get(path) !== sha).map(([path]) => path);
  if (differing.length) {
    fail(
      `the candidate ${commit} holds workflow files that differ from ${branch} or are not on it: ${differing.join(", ")}. GitHub does not let this workflow's token create a release at such a commit. ` +
        `Take a newer commit of ${branch} as the candidate, run the real-device check again on its installers, and start this workflow with the new acceptance record`,
    );
  }
}

/**
 * The release. `gh(args, options)` runs the GitHub CLI and returns its stdout,
 * throwing on a non-zero exit; tests pass a fake one.
 */
export function release({ gh, repo, workDir, log = console.log, ...raw }) {
  const input = readInputs(raw);
  const { tag, version } = input;
  const record = readRecord(gh, repo, input);
  const { commit } = record;
  log(`acceptance record: ${record.url ?? input.commentId} (issue #${record.issue}), commit ${commit}`);
  const artifactName = `pullcept-installers-${commit}`;

  // 1. The tag is new: no git tag and no release (drafts included) carries it.
  const refs = JSON.parse(gh(["api", `repos/${repo}/git/matching-refs/tags/${tag}`]));
  if (refs.some((ref) => ref.ref === `refs/tags/${tag}`)) fail(`the tag ${tag} already exists`);
  const tags = gh(["api", "--paginate", `repos/${repo}/releases?per_page=100`, "--jq", ".[].tag_name"]).split(/\r?\n/);
  if (tags.includes(tag)) fail(`a release (or draft) for ${tag} already exists`);

  // 2. The CI run of the push of that commit to main, successful.
  const runs = JSON.parse(gh(["api", `repos/${repo}/actions/workflows/ci.yml/runs?head_sha=${commit}&event=push&branch=main&status=success&per_page=100`])).workflow_runs ?? [];
  const run = runs.filter((r) => r.head_sha === commit && r.event === "push" && r.head_branch === "main" && r.conclusion === "success").sort((a, b) => b.id - a.id)[0];
  if (!run) fail(`no successful CI run of a push to main for ${commit}`);
  log(`CI run: ${run.html_url ?? run.id}`);

  // 3. Its installers artifact, not expired.
  const artifacts = JSON.parse(gh(["api", `repos/${repo}/actions/runs/${run.id}/artifacts?name=${artifactName}`])).artifacts ?? [];
  const artifact = artifacts.find((a) => a.name === artifactName);
  if (!artifact) fail(`CI run ${run.id} has no artifact ${artifactName}`);
  if (artifact.expired) fail(`the artifact ${artifactName} of CI run ${run.id} has expired`);

  // 4. Download it and match each installer against the acceptance record.
  const dir = join(workDir, "installers");
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  gh(["run", "download", String(run.id), "-R", repo, "-n", artifactName, "-D", dir]);
  const files = filesUnder(dir);
  const installers = [
    { kind: "NSIS", suffix: "-setup.exe", recorded: record.nsis },
    ...MSI_LANGUAGES.map((language) => ({ kind: `${language} MSI`, suffix: `_${language}.msi`, recorded: record.msi[language] })),
  ];
  for (const installer of installers) {
    const found = files.filter((file) => file.endsWith(installer.suffix));
    if (found.length !== 1 || files.length !== installers.length) {
      fail(`the artifact must hold one each of ${installers.map(({ suffix }) => `*${suffix}`).join(", ")}, and nothing else; it holds: ${files.map((file) => basename(file)).join(", ") || "nothing"}`);
    }
    installer.path = found[0];
  }
  for (const installer of installers) {
    installer.name = basename(installer.path);
    installer.expected = installer.recorded.sha256;
    if (installer.name !== installer.recorded.name) fail(`the artifact's ${installer.kind} is ${installer.name}, the acceptance record names ${installer.recorded.name}`);
    if (!installer.name.includes(`_${version}_`)) fail(`the ${installer.kind} ${installer.name} is not version ${version}`);
    const actual = sha256(installer.path);
    if (actual !== installer.expected) fail(`the ${installer.kind} ${installer.name} has SHA-256 ${actual}, the acceptance record says ${installer.expected}`);
    log(`${installer.kind} ${installer.name}: SHA-256 matches`);
  }

  // 5. The commit's workflow files are the default branch's. Read last, right before
  //    the draft, so that a workflow change merged meanwhile is still seen.
  checkWorkflows(gh, repo, commit);

  // 6. Draft, attach, then publish as Latest. A failure deletes the draft.
  const marker = join(workDir, "release-draft-id");
  const created = JSON.parse(
    gh(["api", "--method", "POST", `repos/${repo}/releases`, "-f", `tag_name=${tag}`, "-f", `target_commitish=${commit}`, "-f", `name=${tag}`, "-f", `body=${input.summary}`, "-F", "draft=true", "-F", "generate_release_notes=true"]),
  );
  writeFileSync(marker, String(created.id));
  try {
    for (const installer of installers) {
      const url = `https://uploads.github.com/repos/${repo}/releases/${created.id}/assets?name=${encodeURIComponent(installer.name)}`;
      const asset = JSON.parse(gh(["api", "--method", "POST", "-H", "Content-Type: application/octet-stream", url, "--input", installer.path]));
      if (asset.digest && asset.digest !== `sha256:${installer.expected}`) fail(`the attached ${installer.name} has digest ${asset.digest}, expected sha256:${installer.expected}`);
      log(`attached ${installer.name}`);
    }
    const published = JSON.parse(gh(["api", "--method", "PATCH", `repos/${repo}/releases/${created.id}`, "-F", "draft=false", "-f", "make_latest=true"]));
    if (published.draft !== false) fail(`the release ${tag} is still a draft after publishing`);
    rmSync(marker, { force: true });
    log(`published ${published.html_url ?? tag} as Latest`);
    return published;
  } catch (error) {
    try {
      cleanup({ gh, repo, workDir, log });
    } catch (cleanupError) {
      log(`the draft could not be deleted here (the workflow's cleanup step retries): ${cleanupError.message}`);
    }
    throw error;
  }
}

/** Deletes the draft this run created, if one is left. A published release is never touched. */
export function cleanup({ gh, repo, workDir, log = console.log }) {
  const marker = join(workDir, "release-draft-id");
  if (!existsSync(marker)) return false;
  const id = readFileSync(marker, "utf8").trim();
  const draft = gh(["api", `repos/${repo}/releases/${id}`, "--jq", ".draft"]).trim();
  if (draft === "true") {
    gh(["api", "--method", "DELETE", `repos/${repo}/releases/${id}`]);
    log(`deleted the draft release ${id}`);
  }
  rmSync(marker, { force: true });
  return draft === "true";
}

function realGh(args) {
  const result = spawnSync("gh", args, { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
  if (result.status !== 0) throw new Error(`gh ${args.slice(0, 3).join(" ")} failed: ${(result.stderr || result.error?.message || "").trim()}`);
  return result.stdout;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const env = process.env;
  const options = { gh: realGh, repo: env.GITHUB_REPOSITORY, workDir: env.RUNNER_TEMP };
  try {
    if (!options.repo || !options.workDir) fail("GITHUB_REPOSITORY and RUNNER_TEMP are required");
    if (process.argv[2] === "cleanup") cleanup(options);
    else release({ ...options, tag: env.TAG, record: env.ACCEPTANCE_RECORD, summary: env.SUMMARY });
  } catch (error) {
    console.error(`::error::${error.message}`);
    process.exit(1);
  }
}
