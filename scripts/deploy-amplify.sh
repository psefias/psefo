#!/usr/bin/env bash
set -euo pipefail

# Owner-authorized static site deployment to AWS Amplify Hosting (manual ZIP upload).
#
# Security design:
#   - No repository connection and no GitHub tokens stored in AWS.
#   - Auto-build is disabled; only an IAM principal authorized on AWS_PROFILE can publish.
#   - Static bundle is assembled locally after verifying spec/paper parity and required assets.
#   - Enforces HSTS, X-Content-Type-Options, SAMEORIGIN framing, Referrer-Policy,
#     Permissions-Policy, and application/wasm MIME headers.
#
# Required environment variables:
#   AWS_PROFILE       AWS CLI profile authorized to manage Amplify in the target account
#   DOMAIN_NAME       Root Route 53 domain hosted in the target account (e.g. example.com)
#
# Optional environment variables:
#   SUBDOMAIN_PREFIX  Subdomain label (e.g. psefo for psefo.example.com; default: empty = apex)
#   AWS_REGION        AWS region for Amplify Hosting (default: us-east-1)
#   APP_NAME          Amplify app name (default: psefo-site)
#   BRANCH_NAME       Amplify branch name (default: production)

: "${AWS_PROFILE:?Set AWS_PROFILE to an authorized AWS CLI profile}"
: "${DOMAIN_NAME:?Set DOMAIN_NAME to the root domain hosted in Route 53}"

SUBDOMAIN_PREFIX="${SUBDOMAIN_PREFIX:-}"
AWS_REGION="${AWS_REGION:-us-east-1}"
APP_NAME="${APP_NAME:-psefo-site}"
BRANCH_NAME="${BRANCH_NAME:-production}"

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DOCS_DIR="${REPO_ROOT}/docs"

if [ -n "${SUBDOMAIN_PREFIX}" ]; then
  FQDN="${SUBDOMAIN_PREFIX}.${DOMAIN_NAME}"
else
  FQDN="${DOMAIN_NAME}"
fi

# 1. Verify caller identity (never prints credentials)
CALLER_ARN="$(aws sts get-caller-identity --profile "${AWS_PROFILE}" --query 'Arn' --output text)"
echo "==> Authorized caller: ${CALLER_ARN}"
echo "==> Target: Amplify app '${APP_NAME}' (branch '${BRANCH_NAME}') in ${AWS_REGION} -> https://${FQDN}/"

# 2. Pre-flight static integrity & spec/paper parity checks
for required in index.html docs.html schema-check.html architecture.html spec/STANDARD.md spec/language.md neural-architecture.md wasm/psefo_wasm.js wasm/psefo_wasm_bg.wasm paper/psefo-arxiv.pdf; do
  if [ ! -f "${DOCS_DIR}/${required}" ]; then
    echo "ERROR: missing required site asset: docs/${required}" >&2
    exit 1
  fi
done

for spec_file in grammar.ebnf psefo-1.schema.json psefo-check-1.schema.json; do
  diff -u "${REPO_ROOT}/spec/${spec_file}" "${DOCS_DIR}/spec/${spec_file}" >/dev/null
done
cmp -s "${REPO_ROOT}/paper/psefo-arxiv.pdf" "${DOCS_DIR}/paper/psefo-arxiv.pdf"
echo "==> Verified site assets, spec parity, and paper parity."

# 3. Custom HTTP security & WASM headers
CUSTOM_HEADERS="$(cat <<'EOF'
customHeaders:
  - pattern: '**/*'
    headers:
      - key: Strict-Transport-Security
        value: 'max-age=63072000; includeSubDomains; preload'
      - key: X-Content-Type-Options
        value: 'nosniff'
      - key: X-Frame-Options
        value: 'SAMEORIGIN'
      - key: Content-Security-Policy
        value: "frame-ancestors 'self'"
      - key: Referrer-Policy
        value: 'strict-origin-when-cross-origin'
      - key: Permissions-Policy
        value: 'camera=(), microphone=(), geolocation=()'
      - key: Cache-Control
        value: 'public, max-age=300, must-revalidate'
  - pattern: '**/*.wasm'
    headers:
      - key: Content-Type
        value: 'application/wasm'
      - key: Cache-Control
        value: 'public, max-age=31536000, immutable'
  - pattern: 'fonts/**'
    headers:
      - key: Cache-Control
        value: 'public, max-age=31536000, immutable'
EOF
)"

# 4. Create or update Amplify app (manual-only, no repository or OAuth token)
APP_ID="$(aws amplify list-apps --region "${AWS_REGION}" --profile "${AWS_PROFILE}" \
  --query "apps[?name=='${APP_NAME}'].appId | [0]" --output text)"

if [ -z "${APP_ID}" ] || [ "${APP_ID}" = "None" ]; then
  echo "==> Creating Amplify Hosting app '${APP_NAME}' (manual deployment only)..."
  APP_ID="$(aws amplify create-app \
    --region "${AWS_REGION}" \
    --profile "${AWS_PROFILE}" \
    --name "${APP_NAME}" \
    --description "Psefo static specification and WASM workbench (owner-authorized manual deploys)" \
    --platform WEB \
    --no-enable-branch-auto-build \
    --no-enable-branch-auto-deletion \
    --no-enable-basic-auth \
    --no-enable-auto-branch-creation \
    --custom-headers "${CUSTOM_HEADERS}" \
    --query 'app.appId' --output text)"
else
  echo "==> Updating security headers on existing Amplify app ${APP_ID}..."
  aws amplify update-app \
    --region "${AWS_REGION}" \
    --profile "${AWS_PROFILE}" \
    --app-id "${APP_ID}" \
    --no-enable-branch-auto-build \
    --no-enable-branch-auto-deletion \
    --no-enable-auto-branch-creation \
    --custom-headers "${CUSTOM_HEADERS}" >/dev/null
fi
echo "==> Amplify App ID: ${APP_ID}"

# 5. Create branch (manual deploys only, no PR previews, no auto-build)
if ! aws amplify get-branch \
  --region "${AWS_REGION}" \
  --profile "${AWS_PROFILE}" \
  --app-id "${APP_ID}" \
  --branch-name "${BRANCH_NAME}" >/dev/null 2>&1; then
  echo "==> Creating Amplify branch '${BRANCH_NAME}'..."
  aws amplify create-branch \
    --region "${AWS_REGION}" \
    --profile "${AWS_PROFILE}" \
    --app-id "${APP_ID}" \
    --branch-name "${BRANCH_NAME}" \
    --stage PRODUCTION \
    --no-enable-auto-build \
    --no-enable-pull-request-preview \
    --no-enable-basic-auth >/dev/null
fi

# 6. Package docs/ cleanly in an isolated temp directory
TMPDIR="$(mktemp -d)"
trap 'rm -rf "${TMPDIR}"' EXIT
ZIP_PATH="${TMPDIR}/site.zip"

(
  cd "${DOCS_DIR}"
  zip -q -r "${ZIP_PATH}" . -x '*.DS_Store' '*/.DS_Store' '*.map' '.git*'
)
ZIP_SIZE="$(wc -c < "${ZIP_PATH}" | tr -d ' ')"
echo "==> Packaged docs/ bundle (${ZIP_SIZE} bytes)."

# 7. Create manual deployment, upload ZIP without logging pre-signed URL, and start deployment
DEPLOY_JSON="$(aws amplify create-deployment \
  --region "${AWS_REGION}" \
  --profile "${AWS_PROFILE}" \
  --app-id "${APP_ID}" \
  --branch-name "${BRANCH_NAME}" \
  --output json)"

JOB_ID="$(printf '%s' "${DEPLOY_JSON}" | python3 -c 'import sys, json; print(json.load(sys.stdin)["jobId"])')"
UPLOAD_URL="$(printf '%s' "${DEPLOY_JSON}" | python3 -c 'import sys, json; print(json.load(sys.stdin)["zipUploadUrl"])')"

echo "==> Uploading bundle for deployment job ${JOB_ID}..."
curl --fail --silent --show-error -X PUT -H "Content-Type: application/zip" --upload-file "${ZIP_PATH}" "${UPLOAD_URL}"
unset UPLOAD_URL DEPLOY_JSON

aws amplify start-deployment \
  --region "${AWS_REGION}" \
  --profile "${AWS_PROFILE}" \
  --app-id "${APP_ID}" \
  --branch-name "${BRANCH_NAME}" \
  --job-id "${JOB_ID}" >/dev/null

echo "==> Waiting for Amplify deployment job ${JOB_ID}..."
for _ in $(seq 1 60); do
  STATUS="$(aws amplify get-job \
    --region "${AWS_REGION}" \
    --profile "${AWS_PROFILE}" \
    --app-id "${APP_ID}" \
    --branch-name "${BRANCH_NAME}" \
    --job-id "${JOB_ID}" \
    --query 'job.summary.status' --output text)"
  case "${STATUS}" in
    SUCCEED)
      echo "==> Deployment job ${JOB_ID} SUCCEEDED."
      break
      ;;
    FAILED|CANCELLED)
      echo "ERROR: Deployment job ${JOB_ID} ended with status ${STATUS}" >&2
      exit 1
      ;;
    *)
      sleep 3
      ;;
  esac
done

if [ "${STATUS:-}" != "SUCCEED" ]; then
  echo "ERROR: Timed out waiting for deployment job ${JOB_ID} (last status: ${STATUS:-unknown})" >&2
  exit 1
fi

# 8. Attach custom domain (Route 53 in same account auto-provisions ACM TLS + DNS)
if ! aws amplify get-domain-association \
  --region "${AWS_REGION}" \
  --profile "${AWS_PROFILE}" \
  --app-id "${APP_ID}" \
  --domain-name "${DOMAIN_NAME}" >/dev/null 2>&1; then
  echo "==> Creating Amplify domain association for https://${FQDN}/..."
  aws amplify create-domain-association \
    --region "${AWS_REGION}" \
    --profile "${AWS_PROFILE}" \
    --app-id "${APP_ID}" \
    --domain-name "${DOMAIN_NAME}" \
    --no-enable-auto-sub-domain \
    --sub-domain-settings "prefix=${SUBDOMAIN_PREFIX},branchName=${BRANCH_NAME}" >/dev/null
fi

DOMAIN_STATUS="$(aws amplify get-domain-association \
  --region "${AWS_REGION}" \
  --profile "${AWS_PROFILE}" \
  --app-id "${APP_ID}" \
  --domain-name "${DOMAIN_NAME}" \
  --query 'domainAssociation.domainStatus' --output text)"

DEFAULT_DOMAIN="$(aws amplify get-app \
  --region "${AWS_REGION}" \
  --profile "${AWS_PROFILE}" \
  --app-id "${APP_ID}" \
  --query 'app.defaultDomain' --output text)"

echo "==> Default Amplify URL: https://${BRANCH_NAME}.${DEFAULT_DOMAIN}/"
echo "==> Custom domain https://${FQDN}/ status: ${DOMAIN_STATUS}"
