// Creates a release from the installers the candidate commit's main CI built and
// checked, after matching them against the SHA-256 the acceptance record holds
// (#734). Nothing is built here, and nothing is published before every match.
//
// The release is created as a draft, the installers are attached to it, and it is
// published as Latest only once both are attached. Any failure deletes the draft
// this run made and exits non-zero with the reason.
//
// Run by .github/workflows/cd.yml:
//   node scripts/release-verified.mjs           create, attach, publish
//   node scripts/release-verified.mjs cleanup   delete the draft a killed run left
// Inputs come from the environment: TAG, COMMIT, NSIS_SHA256, MSI_SHA256, SUMMARY,
// GITHUB_REPOSITORY, RUNNER_TEMP. `gh` reads GH_TOKEN itself.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";

export class ReleaseError extends Error {}

const fail = (message) => {
  throw new ReleaseError(message);
};

/** Validates the dispatch inputs and returns them normalized. */
export function readInputs({ tag, commit, nsisSha256, msiSha256, summary }) {
  const sha = (value, label) => {
    const hex = String(value ?? "").trim().toLowerCase().replace(/^sha256:/, "");
    if (!/^[0-9a-f]{64}$/.test(hex)) fail(`${label} is not a SHA-256 (64 hex digits): "${value ?? ""}"`);
    return hex;
  };
  tag = String(tag ?? "").trim();
  commit = String(commit ?? "").trim().toLowerCase();
  if (!/^v\d+\.\d+\.\d+$/.test(tag)) fail(`the tag is not vMAJOR.MINOR.PATCH: "${tag}"`);
  if (!/^[0-9a-f]{40}$/.test(commit)) fail(`the commit is not a full 40-digit SHA: "${commit}"`);
  summary = String(summary ?? "").trim();
  if (!summary) fail("the release summary is empty");
  return { tag, version: tag.slice(1), commit, nsisSha256: sha(nsisSha256, "the NSIS SHA-256"), msiSha256: sha(msiSha256, "the MSI SHA-256"), summary };
}

/** Every file under `dir`, recursively. */
function filesUnder(dir) {
  return readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => join(entry.parentPath ?? entry.path, entry.name));
}

const sha256 = (path) => createHash("sha256").update(readFileSync(path)).digest("hex");

/**
 * The release. `gh(args, options)` runs the GitHub CLI and returns its stdout,
 * throwing on a non-zero exit; tests pass a fake one.
 */
export function release({ gh, repo, workDir, log = console.log, ...raw }) {
  const input = readInputs(raw);
  const { tag, version, commit } = input;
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
  const nsis = files.filter((file) => file.endsWith("-setup.exe"));
  const msi = files.filter((file) => file.endsWith(".msi"));
  if (nsis.length !== 1 || msi.length !== 1 || files.length !== 2) {
    fail(`the artifact must hold one NSIS (*-setup.exe) and one MSI, and nothing else; it holds: ${files.map((file) => basename(file)).join(", ") || "nothing"}`);
  }
  const installers = [
    { kind: "NSIS", path: nsis[0], expected: input.nsisSha256 },
    { kind: "MSI", path: msi[0], expected: input.msiSha256 },
  ];
  for (const installer of installers) {
    installer.name = basename(installer.path);
    if (!installer.name.includes(`_${version}_`)) fail(`the ${installer.kind} ${installer.name} is not version ${version}`);
    const actual = sha256(installer.path);
    if (actual !== installer.expected) fail(`the ${installer.kind} ${installer.name} has SHA-256 ${actual}, the acceptance record says ${installer.expected}`);
    log(`${installer.kind} ${installer.name}: SHA-256 matches`);
  }

  // 5. Draft, attach, then publish as Latest. A failure deletes the draft.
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
    else release({ ...options, tag: env.TAG, commit: env.COMMIT, nsisSha256: env.NSIS_SHA256, msiSha256: env.MSI_SHA256, summary: env.SUMMARY });
  } catch (error) {
    console.error(`::error::${error.message}`);
    process.exit(1);
  }
}
