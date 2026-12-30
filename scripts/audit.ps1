param(
    [string]$BinaryPath = "target/release/terminus-m.exe",
    [int]$Port = 1423
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$RepoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $RepoRoot

function Fail([string]$msg) {
    Write-Host "[AUDIT FAIL] $msg" -ForegroundColor Red
    exit 1
}

function Pass([string]$msg) {
    Write-Host "[AUDIT PASS] $msg" -ForegroundColor Green
}

try {
    Write-Host "=== TerminusM Automated Regression Audit ===" -ForegroundColor Cyan

    # 1. JS Syntax Gate
    $jsFiles = Get-ChildItem -Path "ui" -Filter "*.js" -File | Select-Object -ExpandProperty FullName
    if ($jsFiles.Count -eq 0) { Fail "No JS files found in ui/" }
    foreach ($f in $jsFiles) {
        node --check $f
        if ($LASTEXITCODE -ne 0) { Fail "JS syntax check failed for $f" }
    }
    Pass "Gate 1/6: JS syntax clean ($($jsFiles.Count) files)"

    # 2. UI Design & Hygiene Gate
    $impeccable = $null
    if ($env:IMPECCABLE_CMD -and (Test-Path $env:IMPECCABLE_CMD)) {
        $impeccable = $env:IMPECCABLE_CMD
    } else {
        $cmdOnPath = Get-Command "impeccable.cmd" -ErrorAction SilentlyContinue
        if ($cmdOnPath) {
            $impeccable = $cmdOnPath.Source
        } elseif ($env:USERPROFILE) {
            $candidate = Join-Path $env:USERPROFILE ".gemini\config\skills\impeccable\scripts\impeccable.cmd"
            if (Test-Path $candidate) { $impeccable = $candidate }
        }
    }
    if ($impeccable) {
        $rawImp = & $impeccable detect --json ui/index.html ui/styles.css
        $primaryCount = ($rawImp | node -e "const d = JSON.parse(require('fs').readFileSync(0,'utf8')); console.log(d.summary?.primaryCount ?? d.primary?.length ?? 0);")
        if ([int]$primaryCount -ne 0) {
            Fail "impeccable detect reported PRIMARY_COUNT=$primaryCount"
        }
        Pass "Gate 2/6: UI hygiene clean (PRIMARY_COUNT=0)"
    } else {
        Write-Host "[AUDIT SKIP] Gate 2/6: impeccable.cmd not installed" -ForegroundColor Yellow
    }

    # 3. Frontend & Backend Critical Wiring Audit
    $appJs = Get-Content "ui/app.js" -Raw
    $apiRs = Get-Content "src/api.rs" -Raw
    $requiredDomIds = @(
        "dsp-engine-select",
        "dsp-mode-select",
        "dsp-intensity-select",
        "dsp-output-select",
        "dsp-crossfade-select",
        "studio-rail-spectrum",
        "auto-mode-pill",
        "sound-pipeline-val",
        "sound-auto-headroom-val",
        "download-update-btn",
        "apply-update-btn",
        "clear-audio-cache-btn",
        "clear-all-data-btn",
        "reorderQueue",
        "queue-drag-handle"
    )
    foreach ($id in $requiredDomIds) {
        if (-not $appJs.Contains($id)) { Fail "Missing critical DOM id '$id' in ui/app.js" }
    }
    $requiredRoutes = @(
        "/api/engine/state",
        "/api/engine/play",
        "/api/engine/seek",
        "/api/engine/wasapi-mode",
        "/api/engine/crossfade",
        "/api/engine/preload-next",
        "/api/audio/output-device",
        "/api/audio/auto-profile",
        "/api/app/update-status",
        "/api/app/download-update",
        "/api/app/apply-update",
        "/api/data/clear-cache",
        "/api/data/clear-all"
    )
    foreach ($rt in $requiredRoutes) {
        if (-not $apiRs.Contains($rt)) { Fail "Missing API route '$rt' in src/api.rs" }
        if (-not $appJs.Contains($rt) -and -not ((Get-Content "ui/audio-dsp.js" -Raw).Contains($rt))) {
            Fail "Route '$rt' is not referenced by frontend"
        }
    }
    $mainRs = Get-Content "src/main.rs" -Raw
    $streamRs = Get-Content "src/ytmusic/stream.rs" -Raw
    if (-not $mainRs.Contains("shutdown_timeout")) {
        Fail "Missing bounded Tokio shutdown_timeout in src/main.rs"
    }
    if (-not $streamRs.Contains("kill_on_drop") -or -not $streamRs.Contains("kill_process_tree")) {
        Fail "Missing yt-dlp kill_on_drop / kill_process_tree guard in src/ytmusic/stream.rs"
    }
    Pass "Gate 3/6: Critical DOM IDs and API routes verified"

    # 4. Rust Lint Gate
    cargo clippy --all-targets -- -D warnings
    if ($LASTEXITCODE -ne 0) { Fail "cargo clippy failed" }
    Pass "Gate 4/6: cargo clippy clean (0 warnings)"

    # 5. Rust Unit & Audio Regression Tests
    cargo test
    if ($LASTEXITCODE -ne 0) { Fail "cargo test failed" }
    Pass "Gate 5/6: cargo test passed"

    # 6. Isolated Live End-to-End Engine Smoke Audit (60s WAV)
    $resolvedBin = Resolve-Path $BinaryPath -ErrorAction SilentlyContinue
    if (-not $resolvedBin) { Fail "Binary not found at $BinaryPath" }

    $tmpDir = Join-Path $env:TEMP ("terminusm_audit_" + [guid]::NewGuid().ToString("N").Substring(0, 8))
    $cacheDir = Join-Path $tmpDir "audio_cache"
    New-Item -ItemType Directory -Force -Path $cacheDir | Out-Null
    $wavPath = Join-Path $cacheDir "AUDIT60SEC.wav"
    $outFile = Join-Path $tmpDir "stdout.log"
    $errFile = Join-Path $tmpDir "stderr.log"

    # Generate a valid 60-second 44.1kHz stereo PCM WAV (tests real decode, Rubato 44.1->48k, duration, seek, pause)
    python -c @"
import math, struct, wave
sr, dur, freq = 44100, 60, 440.0
n = sr * dur
with wave.open(r'$wavPath', 'wb') as w:
    w.setnchannels(2)
    w.setsampwidth(2)
    w.setframerate(sr)
    chunk = 4410
    for start in range(0, n, chunk):
        frames = bytearray()
        end = min(n, start + chunk)
        for i in range(start, end):
            s = int(math.sin(2.0 * math.pi * freq * i / sr) * 12000)
            frames += struct.pack('<hh', s, s)
        w.writeframes(frames)
"@
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $wavPath)) { Fail "Failed to generate 60s test WAV" }

    $proc = Start-Process -FilePath $resolvedBin.Path -ArgumentList "--web","--port","$Port","--data-dir",$tmpDir -PassThru -RedirectStandardOutput $outFile -RedirectStandardError $errFile
    try {
        $base = "http://127.0.0.1:$Port"
        $ready = $false
        for ($i = 0; $i -lt 40; $i++) {
            Start-Sleep -Milliseconds 150
            try {
                $h = Invoke-RestMethod -Uri "$base/api/health" -TimeoutSec 2
                if ($h.ok) { $ready = $true; break }
            } catch {}
        }
        if (-not $ready) { Fail "Audit server did not start on $base" }

        $dev = Invoke-RestMethod -Uri "$base/api/audio/output-device" -TimeoutSec 3
        if (-not $dev.formFactor) { Fail "/api/audio/output-device returned empty formFactor" }

        $apBody = @{
            features = @{
                sub = 0.28; bass = 0.25; lowMid = 0.14; vocal = 0.18; presence = 0.12; brilliance = 0.08; air = 0.04;
                spectralTilt = -4.5; crestFactor = 7.2; transientFlux = 0.65; vocalMidRatio = 0.42; stereoWidth = 0.48; sampleConfidence = 0.92
            }
            loudnessDb = 6.0; outputMode = "speakers"; intensity = "balanced"
        } | ConvertTo-Json -Depth 5
        $ap = Invoke-RestMethod -Uri "$base/api/audio/auto-profile" -Method Post -ContentType "application/json" -Body $apBody
        if ([double]$ap.headroomDb -ne 0.0) { Fail "Expected auto headroomDb == 0.0, got $($ap.headroomDb)" }
        if ([double]$ap.width -lt 1.02 -or [double]$ap.width -gt 1.25) { Fail "Expected clean speaker width 1.02..1.25, got $($ap.width)" }
        if ([double]$ap.crossfeed -ne 0.0) { Fail "Expected speaker crossfeed == 0.0, got $($ap.crossfeed)" }

        # Mute volume during automated live engine smoke test so no audible beep interrupts the user
        Invoke-RestMethod -Uri "$base/api/engine/volume" -Method Post -ContentType "application/json" -Body '{"volume":0.0,"muted":true}' | Out-Null

        # Verify crossfade setting and preload-next endpoint respond & update snapshot
        Invoke-RestMethod -Uri "$base/api/engine/crossfade" -Method Post -ContentType "application/json" -Body '{"seconds":2.0}' | Out-Null
        Invoke-RestMethod -Uri "$base/api/engine/preload-next" -Method Post -ContentType "application/json" -Body 'null' | Out-Null
        Start-Sleep -Milliseconds 120
        $stXf = Invoke-RestMethod -Uri "$base/api/engine/state" -TimeoutSec 2
        if ([Math]::Abs([double]$stXf.crossfadeSec - 2.0) -gt 0.01) {
            Fail "Expected crossfadeSec == 2.0, got $($stXf.crossfadeSec)"
        }
        Invoke-RestMethod -Uri "$base/api/engine/crossfade" -Method Post -ContentType "application/json" -Body '{"seconds":3.0}' | Out-Null

        # Play 60s local WAV via Native Rust Engine
        $playBody = @{
            videoId = "AUDIT60SEC"
            title = "Audit 60s"
            artist = "TerminusM"
            resumeAt = 0.0
            playSeq = 7
            durationHintSec = 60.0
        } | ConvertTo-Json
        Invoke-RestMethod -Uri "$base/api/engine/play" -Method Post -ContentType "application/json" -Body $playBody | Out-Null

        $st = $null
        for ($i = 0; $i -lt 30; $i++) {
            Start-Sleep -Milliseconds 120
            $s = Invoke-RestMethod -Uri "$base/api/engine/state" -TimeoutSec 2
            if ($s.playSeq -eq 7 -and $s.playing) { $st = $s; break }
        }
        if (-not $st) { Fail "Engine did not enter playing state for AUDIT60SEC with playSeq=7" }
        if ([double]$st.durationSec -lt 59.0) {
            Fail "Duration regression! Expected >= 59.0s, got $($st.durationSec)s"
        }

        # Seek to 30.0s and confirm position jumps cleanly
        Invoke-RestMethod -Uri "$base/api/engine/seek" -Method Post -ContentType "application/json" -Body '{"positionSec":30.0}' | Out-Null
        Start-Sleep -Milliseconds 250
        $stSeek = Invoke-RestMethod -Uri "$base/api/engine/state" -TimeoutSec 2
        if ([double]$stSeek.positionSec -lt 28.0 -or [double]$stSeek.positionSec -gt 35.0) {
            Fail "Seek regression! Expected ~30s, got $($stSeek.positionSec)s"
        }

        # Pause and confirm hardware releases cleanly (idle)
        Invoke-RestMethod -Uri "$base/api/engine/pause" -Method Post | Out-Null
        Start-Sleep -Milliseconds 200
        $stPause = Invoke-RestMethod -Uri "$base/api/engine/state" -TimeoutSec 2
        if ($stPause.playing) { Fail "Engine still reporting playing=true after pause" }
        if ($stPause.wasapiModeActive -ne "idle" -and $stPause.wasapiModeActive -ne "unavailable") {
            Fail "Expected WASAPI active mode to release to idle on pause, got $($stPause.wasapiModeActive)"
        }

        Invoke-RestMethod -Uri "$base/api/engine/stop" -Method Post | Out-Null
        Pass "Gate 6/6: Live E2E engine audit passed (duration=$($st.durationSec)s, seek=$($stSeek.positionSec)s, playSeq=$($st.playSeq), pause=$($stPause.wasapiModeActive))"
    } finally {
        if ($proc -and -not $proc.HasExited) {
            Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
            $proc.WaitForExit(3000) | Out-Null
        }
        Start-Sleep -Milliseconds 250
        if (Test-Path $tmpDir) { Remove-Item -Recurse -Force $tmpDir -ErrorAction SilentlyContinue }
    }

    Write-Host "=== ALL AUDIT GATES PASSED ===" -ForegroundColor Green
} finally {
    Pop-Location
}
