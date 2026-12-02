param(
    [switch]$SkipMavenBuild
)

$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$resourcesRoot = Join-Path $repoRoot 'src-tauri\resources'

Write-Host "Preparing standalone desktop resources in: $resourcesRoot"

# 1. Backend JAR
if (-not $SkipMavenBuild) {
    Write-Host 'Building backend Spring Boot JAR...'
    Push-Location $repoRoot
    try {
        & mvn -DskipTests package
        if ($LASTEXITCODE -ne 0) {
            throw "Maven package failed with exit code $LASTEXITCODE"
        }
    }
    finally {
        Pop-Location
    }
}

$sourceJar = Join-Path $repoRoot 'target\inventory-management-0.0.1-SNAPSHOT.jar'
if (-not (Test-Path $sourceJar)) {
    throw "Backend JAR not found at $sourceJar"
}

if (Test-Path $resourcesRoot) {
    Remove-Item -Recurse -Force $resourcesRoot
}
$backendDir = Join-Path $resourcesRoot 'backend'
New-Item -ItemType Directory -Path $backendDir -Force | Out-Null
Copy-Item -Path $sourceJar -Destination (Join-Path $backendDir 'inventory-management.jar') -Force

# 2. Java 21 Runtime via jlink
function Find-Jdk21Home {
    $candidates = @()
    if ($env:JAVA_HOME) {
        $candidates += $env:JAVA_HOME
    }
    $adoptiumRoot = 'C:\Program Files\Eclipse Adoptium'
    if (Test-Path $adoptiumRoot) {
        $candidates += (Get-ChildItem $adoptiumRoot -Directory | Sort-Object Name -Descending | ForEach-Object { $_.FullName })
    }
    foreach ($dir in $candidates) {
        $jlink = Join-Path $dir 'bin\jlink.exe'
        $jmods = Join-Path $dir 'jmods'
        if ((Test-Path $jlink) -and (Test-Path $jmods)) {
            return $dir
        }
    }
    throw 'Could not find a JDK 21 installation with jlink.exe and jmods.'
}

$jdkHome = Find-Jdk21Home
$jlinkExe = Join-Path $jdkHome 'bin\jlink.exe'
$jreTarget = Join-Path $resourcesRoot 'jre'
$modules = @(
    'java.base',
    'java.compiler',
    'java.desktop',
    'java.instrument',
    'java.logging',
    'java.management',
    'java.naming',
    'java.net.http',
    'java.prefs',
    'java.rmi',
    'java.scripting',
    'java.security.jgss',
    'java.security.sasl',
    'java.sql',
    'java.transaction.xa',
    'java.xml',
    'jdk.charsets',
    'jdk.crypto.ec',
    'jdk.localedata',
    'jdk.management',
    'jdk.naming.dns',
    'jdk.unsupported',
    'jdk.zipfs'
) -join ','

Write-Host "Building trimmed Java 21 runtime from $jdkHome..."
& $jlinkExe `
    --module-path (Join-Path $jdkHome 'jmods') `
    --add-modules $modules `
    --strip-debug `
    --no-man-pages `
    --no-header-files `
    --compress=zip-6 `
    --output $jreTarget
if ($LASTEXITCODE -ne 0) {
    throw "jlink failed with exit code $LASTEXITCODE"
}

# 3. Minimal self-contained PostgreSQL runtime
function Find-PostgresRoot {
    $pgBase = 'C:\Program Files\PostgreSQL'
    if (-not (Test-Path $pgBase)) {
        throw 'PostgreSQL installation not found under C:\Program Files\PostgreSQL'
    }
    $versions = Get-ChildItem $pgBase -Directory | Sort-Object Name -Descending
    foreach ($dir in $versions) {
        $bin = Join-Path $dir.FullName 'bin'
        if ((Test-Path (Join-Path $bin 'postgres.exe')) -and (Test-Path (Join-Path $bin 'initdb.exe'))) {
            return $dir.FullName
        }
    }
    throw 'No PostgreSQL version containing bin\postgres.exe and bin\initdb.exe was found.'
}

$pgRoot = Find-PostgresRoot
$pgDest = Join-Path $resourcesRoot 'postgres'
$pgBinDest = Join-Path $pgDest 'bin'
$pgLibDest = Join-Path $pgDest 'lib'
$pgShareDest = Join-Path $pgDest 'share'

New-Item -ItemType Directory -Path $pgBinDest, $pgLibDest, $pgShareDest -Force | Out-Null

Write-Host "Staging PostgreSQL binaries from $pgRoot..."

$pgExes = @(
    'postgres.exe',
    'initdb.exe',
    'pg_ctl.exe',
    'pg_isready.exe',
    'psql.exe',
    'pg_dump.exe',
    'pg_restore.exe'
)
foreach ($exeName in $pgExes) {
    $src = Join-Path $pgRoot "bin\$exeName"
    if (-not (Test-Path $src)) {
        throw "Required PostgreSQL executable missing: $src"
    }
    Copy-Item -Path $src -Destination $pgBinDest -Force
}

$pgDllPatterns = @(
    'icudt*.dll',
    'icuin*.dll',
    'icuuc*.dll',
    'libcrypto*.dll',
    'libssl*.dll',
    'libpq.dll',
    'libintl*.dll',
    'libiconv*.dll',
    'libwinpthread*.dll',
    'libxml2.dll',
    'libxslt.dll',
    'liblz4.dll',
    'libzstd.dll',
    'zlib1.dll'
)
foreach ($pattern in $pgDllPatterns) {
    Get-ChildItem -Path (Join-Path $pgRoot 'bin') -Filter $pattern -File | ForEach-Object {
        Copy-Item -Path $_.FullName -Destination $pgBinDest -Force
    }
}

# Ensure MSVC runtime DLLs sit alongside postgres.exe on fresh Windows installs
foreach ($vcDll in @('vcruntime140.dll', 'vcruntime140_1.dll', 'msvcp140.dll')) {
    $fromJre = Join-Path $jreTarget "bin\$vcDll"
    $fromSys = Join-Path $env:SystemRoot "System32\$vcDll"
    if (Test-Path $fromJre) {
        Copy-Item -Path $fromJre -Destination $pgBinDest -Force
    } elseif (Test-Path $fromSys) {
        Copy-Item -Path $fromSys -Destination $pgBinDest -Force
    }
}

# Copy PostgreSQL runtime plugin DLLs (charset conversion, plpgsql, snowball, extensions)
Get-ChildItem -Path (Join-Path $pgRoot 'lib') -Filter '*.dll' -File | Where-Object {
    $_.Name -notmatch '(perl|python|pltcl|^wx)'
} | ForEach-Object {
    Copy-Item -Path $_.FullName -Destination $pgLibDest -Force
}

# Copy required share/ assets (excluding documentation and unused gettext locale translations)
Get-ChildItem -Path (Join-Path $pgRoot 'share') -File | ForEach-Object {
    Copy-Item -Path $_.FullName -Destination $pgShareDest -Force
}
foreach ($shareDir in @('extension', 'i18n', 'timezone', 'timezonesets', 'tsearch_data')) {
    $srcDir = Join-Path $pgRoot "share\$shareDir"
    if (Test-Path $srcDir) {
        Copy-Item -Path $srcDir -Destination (Join-Path $pgShareDest $shareDir) -Recurse -Force
    }
}

# Summary sizes
Write-Host ''
Write-Host 'Staged resources summary:'
foreach ($folder in @('backend', 'jre', 'postgres')) {
    $p = Join-Path $resourcesRoot $folder
    $bytes = (Get-ChildItem -Path $p -Recurse -File | Measure-Object -Property Length -Sum).Sum
    Write-Host ("  {0,-10} {1,8:N2} MB" -f $folder, ($bytes / 1MB))
}
$totalBytes = (Get-ChildItem -Path $resourcesRoot -Recurse -File | Measure-Object -Property Length -Sum).Sum
Write-Host ("  {0,-10} {1,8:N2} MB" -f 'TOTAL', ($totalBytes / 1MB))
