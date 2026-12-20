#!/usr/bin/env bash
# Copies api/ (read-only) to $PLODO_API_BUILD_DIR/src and patches the COPY so it can start and be tested.
# api/ itself is never built and never written. Usage: prepare-api-copy.sh   (prints nothing on success)
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=env.sh
. "$here/env.sh"
api_src="$(cd "$here/../../api" && pwd)"
work="$PLODO_API_BUILD_DIR"
case "$work" in "$api_src"*) echo "build dir must be outside api/" >&2; exit 1;; esac

rm -rf "$work/src"; mkdir -p "$work/src"
tar -C "$api_src" --exclude=bin --exclude=obj --exclude=plodo.Backend.API.old -cf - . | tar -C "$work/src" -xf -
prog="$work/src/plodo.Backend.API/Program.cs"

# Finding F-versioning: Program.cs never calls AddApiVersioning, so the API cannot start (Lamar: no registration
# for IApiVersionDescriptionProvider). Patch the COPY only, and only while api/ still lacks the call.
if ! grep -q 'AddApiVersioning' "$prog"; then
  echo "note: api/ Program.cs lacks AddApiVersioning; patching the copy (finding F-versioning)" >&2
  sed -i 's|^builder.Services.AddMvc();|builder.Services.AddMvc();\nbuilder.Services.AddApiVersioning(o => { o.DefaultApiVersion = new Asp.Versioning.ApiVersion(1, 0); o.ReportApiVersions = true; }).AddMvc().AddApiExplorer(o => { o.GroupNameFormat = "'"'"'v'"'"'VVV"; o.SubstituteApiVersionInUrl = true; });|' "$prog"
  grep -q 'AddApiVersioning' "$prog" || { echo "patch did not apply" >&2; exit 1; }
fi
# Program is internal (top-level statements): make it visible to WebApplicationFactory<Program>.
grep -q 'public partial class Program' "$prog" || printf '\npublic partial class Program { }\n' >> "$prog"

# Finding F-xml: ConfigureSwaggerExtension.cs calls IncludeXmlComments for plodo.Backend.API.xml, but the csproj never
# generates it, so any start that resolves the swagger options throws FileNotFound. Generate it in the COPY.
cat > "$work/src/Directory.Build.props" <<'PROPS'
<Project>
  <PropertyGroup>
    <GenerateDocumentationFile>true</GenerateDocumentationFile>
    <NoWarn>$(NoWarn);1591;CS8618;CS8601;CS8604;CS1998</NoWarn>
  </PropertyGroup>
</Project>
PROPS
