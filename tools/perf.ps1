# Phase 10 measurement: time to window, RAM and CPU while idle, per page.
# Usage (PowerShell, after `cargo build --release`): .\tools\perf.ps1
param([string]$Exe = "$PSScriptRoot\..\target\release\astra-client.exe")
. "$PSScriptRoot\winhelp.ps1"
$results = @()
foreach ($page in 'start', 'profile', 'mods', 'skins', 'capes') {
    $env:ASTRA_PREVIEW = "real@$page"
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $Exe -PassThru
    $h = Wait-AppWindow $p 15000
    $toWindow = $sw.ElapsedMilliseconds
    Start-Sleep -Seconds 8          # loading, intro animation, network
    $p.Refresh(); $cpu0 = $p.TotalProcessorTime.TotalMilliseconds
    Start-Sleep -Seconds 10         # idle window
    $p.Refresh(); $cpu1 = $p.TotalProcessorTime.TotalMilliseconds
    $results += [pscustomobject]@{
        page       = $page
        window_ms  = $toWindow
        ws_mb      = [math]::Round($p.WorkingSet64 / 1MB)
        private_mb = [math]::Round($p.PrivateMemorySize64 / 1MB)
        cpu_idle   = "{0:N2} %" -f (($cpu1 - $cpu0) / 10000 / [Environment]::ProcessorCount * 100)
        cpu_ms     = [math]::Round($cpu1 - $cpu0)
    }
    Stop-Process -Id $p.Id -Confirm:$false
    Start-Sleep -Milliseconds 500
}
$results | Format-Table -AutoSize | Out-String -Width 200
Remove-Item Env:ASTRA_PREVIEW
