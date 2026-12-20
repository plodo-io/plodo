# Sourced by the scripts in this folder: the .NET environment (never touches /tmp or the repository).
export DOTNET_ROOT="${DOTNET_ROOT:-/srv/dev/cache/dotnet}"
export PATH="$DOTNET_ROOT:$PATH"
export DOTNET_CLI_HOME="${DOTNET_CLI_HOME:-/srv/dev/cache/dotnet-home}"
export NUGET_PACKAGES="${NUGET_PACKAGES:-/srv/dev/cache/nuget}"
export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1
export TMPDIR="${TMPDIR:-/srv/dev/tmp}"
export PLODO_API_BUILD_DIR="${PLODO_API_BUILD_DIR:-/srv/dev/tmp/plodo-api-build}"
command -v dotnet >/dev/null || { echo "dotnet not found (set DOTNET_ROOT or PATH)" >&2; return 2 2>/dev/null || exit 2; }
