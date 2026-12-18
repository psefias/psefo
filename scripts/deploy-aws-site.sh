#!/usr/bin/env bash
set -euo pipefail

# Idempotent static site provisioning & deployment for https://psefo.psefia.com
# Account: psefia-psefo (310931214106)
# Authoritative DNS: psefia-infrastructure (118690287201) Hosted Zone Z0892426VBE8M5BZOEAZ

SITE_PROFILE="${SITE_PROFILE:-psefia-psefo}"
DNS_PROFILE="${DNS_PROFILE:-psefia-infrastructure}"
HOSTED_ZONE_ID="${HOSTED_ZONE_ID:-Z0892426VBE8M5BZOEAZ}"
DOMAIN="${DOMAIN:-psefo.psefia.com}"
ACCOUNT_ID="$(aws sts get-caller-identity --profile "$SITE_PROFILE" --query 'Account' --output text)"
BUCKET="${BUCKET:-psefo-site-${ACCOUNT_ID}}"
REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DOCS_DIR="${REPO_ROOT}/docs"

echo "==> Account: ${ACCOUNT_ID} (${SITE_PROFILE}) | Domain: ${DOMAIN} | Bucket: ${BUCKET}"

# 1. Verify S3 is active on the standalone account
aws s3api list-buckets --profile "$SITE_PROFILE" >/dev/null

# 2. Private S3 bucket
if ! aws s3api head-bucket --bucket "$BUCKET" --profile "$SITE_PROFILE" 2>/dev/null; then
  echo "==> Creating private S3 bucket ${BUCKET}..."
  aws s3api create-bucket --bucket "$BUCKET" --region us-east-1 --profile "$SITE_PROFILE" >/dev/null
fi
aws s3api put-public-access-block --bucket "$BUCKET" --profile "$SITE_PROFILE" \
  --public-access-block-configuration BlockPublicAcls=true,IgnorePublicAcls=true,BlockPublicPolicy=true,RestrictPublicBuckets=true
aws s3api put-bucket-encryption --bucket "$BUCKET" --profile "$SITE_PROFILE" \
  --server-side-encryption-configuration '{"Rules":[{"ApplyServerSideEncryptionByDefault":{"SSEAlgorithm":"AES256"}}]}'

# 3. ACM Certificate in us-east-1 + automatic Route 53 DNS validation
CERT_ARN="$(aws acm list-certificates --region us-east-1 --profile "$SITE_PROFILE" \
  --query "CertificateSummaryList[?DomainName=='${DOMAIN}'].CertificateArn | [0]" --output text)"
if [ -z "$CERT_ARN" ] || [ "$CERT_ARN" = "None" ]; then
  echo "==> Requesting ACM certificate for ${DOMAIN}..."
  CERT_ARN="$(aws acm request-certificate --region us-east-1 --profile "$SITE_PROFILE" \
    --domain-name "$DOMAIN" --validation-method DNS --query 'CertificateArn' --output text)"
fi
echo "==> ACM Cert: ${CERT_ARN}"

CERT_STATUS="$(aws acm describe-certificate --region us-east-1 --profile "$SITE_PROFILE" --certificate-arn "$CERT_ARN" --query 'Certificate.Status' --output text)"
if [ "$CERT_STATUS" != "ISSUED" ]; then
  for _ in $(seq 1 15); do
    VAL_NAME="$(aws acm describe-certificate --region us-east-1 --profile "$SITE_PROFILE" --certificate-arn "$CERT_ARN" --query 'Certificate.DomainValidationOptions[0].ResourceRecord.Name' --output text)"
    VAL_VALUE="$(aws acm describe-certificate --region us-east-1 --profile "$SITE_PROFILE" --certificate-arn "$CERT_ARN" --query 'Certificate.DomainValidationOptions[0].ResourceRecord.Value' --output text)"
    [ -n "$VAL_NAME" ] && [ "$VAL_NAME" != "None" ] && break
    sleep 2
  done
  echo "==> Upserting ACM DNS validation CNAME in Route 53 (${HOSTED_ZONE_ID})..."
  aws route53 change-resource-record-sets --profile "$DNS_PROFILE" \
    --hosted-zone-id "$HOSTED_ZONE_ID" \
    --change-batch "{
      \"Comment\": \"ACM DNS validation for ${DOMAIN}\",
      \"Changes\": [{
        \"Action\": \"UPSERT\",
        \"ResourceRecordSet\": {
          \"Name\": \"${VAL_NAME}\",
          \"Type\": \"CNAME\",
          \"TTL\": 300,
          \"ResourceRecords\": [{\"Value\": \"${VAL_VALUE}\"}]
        }
      }]
    }" >/dev/null
  echo "==> Waiting for ACM certificate issuance..."
  aws acm wait certificate-validated --region us-east-1 --profile "$SITE_PROFILE" --certificate-arn "$CERT_ARN"
fi

# 4. CloudFront Origin Access Control (OAC)
OAC_NAME="psefo-site-oac"
OAC_ID="$(aws cloudfront list-origin-access-controls --profile "$SITE_PROFILE" \
  --query "OriginAccessControlList.Items[?Name=='${OAC_NAME}'].Id | [0]" --output text)"
if [ -z "$OAC_ID" ] || [ "$OAC_ID" = "None" ]; then
  echo "==> Creating CloudFront OAC..."
  OAC_ID="$(aws cloudfront create-origin-access-control --profile "$SITE_PROFILE" \
    --origin-access-control-config "{
      \"Name\": \"${OAC_NAME}\",
      \"Description\": \"OAC for ${DOMAIN} S3 origin\",
      \"SigningProtocol\": \"sigv4\",
      \"SigningBehavior\": \"always\",
      \"OriginAccessControlOriginType\": \"s3\"
    }" --query 'OriginAccessControl.Id' --output text)"
fi
echo "==> CloudFront OAC: ${OAC_ID}"

# 5. CloudFront Distribution (HTTP/2+3, OAC, CachingOptimized + SecurityHeadersPolicy)
DIST_ID="$(aws cloudfront list-distributions --profile "$SITE_PROFILE" \
  --query "DistributionList.Items[?Aliases.Items[?@=='${DOMAIN}']].Id | [0]" --output text)"
if [ -z "$DIST_ID" ] || [ "$DIST_ID" = "None" ]; then
  echo "==> Creating CloudFront distribution for ${DOMAIN}..."
  CALLER_REF="psefo-site-$(date +%s)"
  DIST_JSON="$(aws cloudfront create-distribution --profile "$SITE_PROFILE" --distribution-config "{
    \"CallerReference\": \"${CALLER_REF}\",
    \"Aliases\": { \"Quantity\": 1, \"Items\": [\"${DOMAIN}\"] },
    \"DefaultRootObject\": \"index.html\",
    \"Origins\": {
      \"Quantity\": 1,
      \"Items\": [{
        \"Id\": \"s3-psefo-site\",
        \"DomainName\": \"${BUCKET}.s3.us-east-1.amazonaws.com\",
        \"OriginAccessControlId\": \"${OAC_ID}\",
        \"S3OriginConfig\": { \"OriginAccessIdentity\": \"\" }
      }]
    },
    \"DefaultCacheBehavior\": {
      \"TargetOriginId\": \"s3-psefo-site\",
      \"ViewerProtocolPolicy\": \"redirect-to-https\",
      \"AllowedMethods\": { \"Quantity\": 2, \"Items\": [\"GET\", \"HEAD\"], \"CachedMethods\": { \"Quantity\": 2, \"Items\": [\"GET\", \"HEAD\"] } },
      \"Compress\": true,
      \"CachePolicyId\": \"658327ea-f89d-4fab-a63d-7e88639e58f6\",
      \"ResponseHeadersPolicyId\": \"eaab4381-ed33-4a86-88ca-d9558dc6cd63\"
    },
    \"Comment\": \"Psefo open standard site (${DOMAIN})\",
    \"Enabled\": true,
    \"PriceClass\": \"PriceClass_All\",
    \"HttpVersion\": \"http2and3\",
    \"IsIPV6Enabled\": true,
    \"ViewerCertificate\": {
      \"ACMCertificateArn\": \"${CERT_ARN}\",
      \"SSLSupportMethod\": \"sni-only\",
      \"MinimumProtocolVersion\": \"TLSv1.2_2021\"
    }
  }")"
  DIST_ID="$(echo "$DIST_JSON" | python3 -c "import sys,json; print(json.load(sys.stdin)['Distribution']['Id'])")"
fi
DIST_DOMAIN="$(aws cloudfront get-distribution --id "$DIST_ID" --profile "$SITE_PROFILE" --query 'Distribution.DomainName' --output text)"
echo "==> CloudFront Distribution: ${DIST_ID} (${DIST_DOMAIN})"

# 6. S3 bucket policy granting CloudFront OAC read access
aws s3api put-bucket-policy --bucket "$BUCKET" --profile "$SITE_PROFILE" --policy "{
  \"Version\": \"2012-10-17\",
  \"Statement\": [{
    \"Sid\": \"AllowCloudFrontOACRead\",
    \"Effect\": \"Allow\",
    \"Principal\": { \"Service\": \"cloudfront.amazonaws.com\" },
    \"Action\": \"s3:GetObject\",
    \"Resource\": \"arn:aws:s3:::${BUCKET}/*\",
    \"Condition\": {
      \"StringEquals\": {
        \"AWS:SourceArn\": \"arn:aws:cloudfront::${ACCOUNT_ID}:distribution/${DIST_ID}\"
      }
    }
  }]
}"

# 7. Route 53 A + AAAA Alias records pointing psefo.psefia.com -> CloudFront
echo "==> Upserting Route 53 A + AAAA Alias records for ${DOMAIN} -> ${DIST_DOMAIN}..."
aws route53 change-resource-record-sets --profile "$DNS_PROFILE" \
  --hosted-zone-id "$HOSTED_ZONE_ID" \
  --change-batch "{
    \"Comment\": \"Point ${DOMAIN} to CloudFront distribution ${DIST_ID} in account ${ACCOUNT_ID}\",
    \"Changes\": [
      {
        \"Action\": \"UPSERT\",
        \"ResourceRecordSet\": {
          \"Name\": \"${DOMAIN}\",
          \"Type\": \"A\",
          \"AliasTarget\": {
            \"HostedZoneId\": \"Z2FDTNDATAQYW2\",
            \"DNSName\": \"${DIST_DOMAIN}\",
            \"EvaluateTargetHealth\": false
          }
        }
      },
      {
        \"Action\": \"UPSERT\",
        \"ResourceRecordSet\": {
          \"Name\": \"${DOMAIN}\",
          \"Type\": \"AAAA\",
          \"AliasTarget\": {
            \"HostedZoneId\": \"Z2FDTNDATAQYW2\",
            \"DNSName\": \"${DIST_DOMAIN}\",
            \"EvaluateTargetHealth\": false
          }
        }
      }
    ]
  }" >/dev/null

# 8. Sync docs/ to S3 with proper Content-Type and cache headers
echo "==> Syncing ${DOCS_DIR} to s3://${BUCKET}/..."
aws s3 sync "${DOCS_DIR}/" "s3://${BUCKET}/" --profile "$SITE_PROFILE" --delete \
  --exclude "fonts/*" --exclude "*.wasm" --cache-control "public, max-age=300, must-revalidate"
aws s3 sync "${DOCS_DIR}/" "s3://${BUCKET}/" --profile "$SITE_PROFILE" \
  --exclude "*" --include "*.wasm" --content-type "application/wasm" \
  --cache-control "public, max-age=31536000, immutable"
aws s3 sync "${DOCS_DIR}/fonts/" "s3://${BUCKET}/fonts/" --profile "$SITE_PROFILE" --delete \
  --cache-control "public, max-age=31536000, immutable"

# 9. Invalidate CloudFront cache
echo "==> Creating CloudFront invalidation..."
aws cloudfront create-invalidation --profile "$SITE_PROFILE" --distribution-id "$DIST_ID" --paths "/*" >/dev/null
echo "==> Deployed successfully! Live URL: https://${DOMAIN}/"
