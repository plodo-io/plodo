# Signs one Windows file with Azure Artifact Signing (the sign jobs of .github/workflows/presenter-release.yml).
#
#   ci/sign-windows.ps1 -File plodo.exe            sign it; needs the GitHub OIDC token (id-token: write) and the variables below
#   ci/sign-windows.ps1 -File plodo.exe -Rehearsal sign it with a throwaway self-signed certificate: a dry run of the steps around
#                                                  the signature, without Azure. Never released.
#
# Environment: SIGNING_TENANT_ID, SIGNING_CLIENT_ID, SIGNING_ENDPOINT, SIGNING_ACCOUNT, SIGNING_PROFILE (none are secrets).
# No client secret: Azure trusts this repository's environment `windows-signing` (docs/presenter/RELEASING.md).
param(
  [Parameter(Mandatory)] [string] $File,
  [switch] $Rehearsal
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$File = (Resolve-Path $File).Path

$signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\signtool.exe" |
  Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $signtool) { throw 'no Windows SDK with signtool' }

# Microsoft's signing plug-in for signtool, pinned by checksum. Fetched in the rehearsal too, so that a broken pin is found early.
$dlibVersion = '1.0.151'
$dlibSha256 = '35375a4bc4e1102da729fc3d8d9925f774c3baae6b8b7ff6398d948ca9ab0d8a'
$work = Join-Path $env:RUNNER_TEMP 'artifact-signing'
$dlib = Join-Path $work 'client\bin\x64\Azure.CodeSigning.Dlib.dll'
if (-not (Test-Path $dlib)) {
  New-Item -ItemType Directory -Force $work | Out-Null
  Invoke-WebRequest -OutFile "$work\client.zip" -Uri "https://api.nuget.org/v3-flatcontainer/microsoft.artifactsigning.client/$dlibVersion/microsoft.artifactsigning.client.$dlibVersion.nupkg"
  $hash = (Get-FileHash "$work\client.zip" -Algorithm SHA256).Hash
  if ($hash -ne $dlibSha256) { throw "Microsoft.ArtifactSigning.Client $dlibVersion has checksum $hash" }
  Expand-Archive "$work\client.zip" "$work\client" -Force
}

if ($Rehearsal) {
  $cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject 'CN=plodo rehearsal, not for release' -CertStoreLocation Cert:\CurrentUser\My
  & $signtool.FullName sign /fd SHA256 /sha1 $cert.Thumbprint $File
  $signature = Get-AuthenticodeSignature $File
  if ($signature.SignerCertificate.Thumbprint -ne $cert.Thumbprint) { throw "$File is not signed" }
  return
}

foreach ($name in 'SIGNING_TENANT_ID', 'SIGNING_CLIENT_ID', 'SIGNING_ENDPOINT', 'SIGNING_ACCOUNT', 'SIGNING_PROFILE') {
  if (-not [Environment]::GetEnvironmentVariable($name)) { throw "$name is not set" }
}
# GitHub's short-lived token for this job, exchanged for an Azure one (workload identity federation).
$token = (Invoke-RestMethod "$env:ACTIONS_ID_TOKEN_REQUEST_URL&audience=api://AzureADTokenExchange" -Headers @{ Authorization = "bearer $env:ACTIONS_ID_TOKEN_REQUEST_TOKEN" }).value
Write-Host "::add-mask::$token"
az login --service-principal --username $env:SIGNING_CLIENT_ID --tenant $env:SIGNING_TENANT_ID --federated-token $token --allow-no-subscriptions --output none
# Asked for now, while GitHub's token is still valid; the CLI keeps it for the plug-in.
az account get-access-token --resource https://codesigning.azure.net --output none

$metadata = Join-Path $work 'metadata.json'
@{
  Endpoint               = $env:SIGNING_ENDPOINT
  CodeSigningAccountName = $env:SIGNING_ACCOUNT
  CertificateProfileName = $env:SIGNING_PROFILE
  # Only the Azure CLI's login above.
  ExcludeCredentials     = @('EnvironmentCredential', 'WorkloadIdentityCredential', 'ManagedIdentityCredential', 'SharedTokenCacheCredential',
    'VisualStudioCredential', 'VisualStudioCodeCredential', 'AzurePowerShellCredential', 'AzureDeveloperCliCredential', 'InteractiveBrowserCredential')
} | ConvertTo-Json | Set-Content $metadata

# The certificates live three days: the timestamp is what keeps a signature valid after that.
& $signtool.FullName sign /v /fd SHA256 /tr http://timestamp.acs.microsoft.com /td SHA256 /dlib $dlib /dmdf $metadata $File
& $signtool.FullName verify /pa /v $File
