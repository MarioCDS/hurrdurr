# Launch from a fresh PowerShell process. Only this process and its children use the test profile.
param(
    [Parameter(Mandatory)][string]$Exe,
    [ValidateRange(0,512)][int]$Workers=0,
    [ValidateRange(2,300)][int]$Seconds=12,
    [switch]$Attach,
    [switch]$Load,
    [switch]$Verify
)
$ErrorActionPreference='Stop'
$Exe=(Resolve-Path $Exe).Path
$name='bench'+[guid]::NewGuid().ToString('N').Substring(0,10)
$dir=(New-Item -ItemType Directory -Path "$pwd\$name").FullName
$env:HURRDURR_CONFIG_PATH="$dir\config.toml"
$env:HURRDURR_SOCKET_PATH="$dir\api.sock"
$env:HURRDURR_CLIENT_SOCKET_PATH="$dir\client.sock"
$env:USERPROFILE=$env:HOME=$env:LOCALAPPDATA=$env:APPDATA=$dir
$env:XDG_CONFIG_HOME=$env:XDG_STATE_HOME=$env:XDG_RUNTIME_DIR=$dir
$env:HURRDURR_ENV=$null
$env:TOKIO_WORKER_THREADS=$null
if($Workers){$env:TOKIO_WORKER_THREADS="$Workers"}
Set-Content $env:HURRDURR_CONFIG_PATH 'onboarding = false' -Encoding ascii
function Invoke-BenchHurrDurr {
    $result = & $Exe --session $name @args
    if($LASTEXITCODE){throw "HurrDurr command failed: $args"}
    $result
}
function Measure-HurrDurrIdle($process,$before,$duration) {
    $process.Refresh()
    if($process.HasExited){throw "process exited"}
    [ordered]@{
        threads=$process.Threads.Count
        privateMiB=[math]::Round($process.PrivateMemorySize64/1MB,2)
        workingMiB=[math]::Round($process.WorkingSet64/1MB,2)
        corePct=[math]::Round(($process.TotalProcessorTime.TotalMilliseconds-$before)*100/$duration,3)
    }
}
$client=$null
$clock=[Diagnostics.Stopwatch]::StartNew()
$server=Start-Process $Exe -ArgumentList "--session $name server" -WorkingDirectory $dir -WindowStyle Hidden -PassThru -RedirectStandardError "$dir\err" -RedirectStandardOutput "$dir\out"
try {
    do {
        if($server.HasExited){Get-Content "$dir\err";throw 'failed to launch'}
        $ErrorActionPreference='Continue'
        $list=& $Exe --session $name workspace list 2>$null
        $ErrorActionPreference='Stop'
        if(!$LASTEXITCODE){break}
        Start-Sleep -Milliseconds 20
    } while($clock.Elapsed.TotalSeconds -lt 10)
    if($LASTEXITCODE){throw 'readiness timed out'}
    $ready=[math]::Round($clock.Elapsed.TotalMilliseconds,1)
    foreach($count in 1,8){
        $initial=($list | ConvertFrom-Json).result.workspaces.Count
        for($i=$initial;$i -lt $count;$i++){
            Invoke-BenchHurrDurr workspace create --cwd $dir --no-focus | Out-Null
        }
        if($Attach -and !$client){
            $client=Start-Process $Exe -ArgumentList "--session $name" -WorkingDirectory $dir -WindowStyle Hidden -PassThru
        }
        Start-Sleep -Seconds 4
        $list=Invoke-BenchHurrDurr workspace list
        $spaces=($list | ConvertFrom-Json).result.workspaces
        if($spaces.Count -ne $count -or ($spaces | Where-Object pane_count -ne 1)){throw "unexpected layout"}
        $server.Refresh()
        $before=$server.TotalProcessorTime.TotalMilliseconds
        if($client){$client.Refresh(); $clientBefore=$client.TotalProcessorTime.TotalMilliseconds}
        $clock.Restart()
        Start-Sleep -Seconds $Seconds
        $duration=$clock.Elapsed.TotalMilliseconds
        $stats=[ordered]@{
            workers=$Workers
            workspaces=$count
            readyMs=$ready
            server=Measure-HurrDurrIdle $server $before $duration
        }
        if($client){$stats.client=Measure-HurrDurrIdle $client $clientBefore $duration}
        $times=1..15 | ForEach-Object {
            $clock.Restart()
            Invoke-BenchHurrDurr workspace list | Out-Null
            $clock.Elapsed.TotalMilliseconds
        }
        $stats.medianMs=[math]::Round(($times|Sort-Object)[7],2)
        $stats | ConvertTo-Json -Compress
    }
    if($Load){
        # A file keeps the completion marker out of the typed command.
        $ids=foreach($space in $spaces){
            (Invoke-BenchHurrDurr pane list --workspace $space.workspace_id | ConvertFrom-Json).result.panes[0].pane_id
        }
        if(($ids | Sort-Object -Unique).Count -ne 8){throw "Missing test pane"}
        $lines=1..5000 | ForEach-Object {"Line $_  " + ('abcdefghij'*6)}
        $lines + "hurrdurr-load-complete-$name" | Set-Content "$dir\load.txt" -Encoding ascii
        $server.Refresh()
        $cpuStart=$server.TotalProcessorTime.TotalMilliseconds
        $clock.Restart()
        foreach($id in $ids){
            Invoke-BenchHurrDurr pane run $id 'cmd.exe /d /c type load.txt' | Out-Null
        }
        foreach($id in $ids){
            Invoke-BenchHurrDurr pane wait-output $id --match "hurrdurr-load-complete-$name" --source recent --timeout 20000 | Out-Null
        }
        $server.Refresh()
        [ordered]@{
            loadMs=[math]::Round($clock.Elapsed.TotalMilliseconds,1)
            serverCpuMs=[math]::Round($server.TotalProcessorTime.TotalMilliseconds-$cpuStart,1)
            afterLoadPrivateMiB=[math]::Round($server.PrivateMemorySize64/1MB,2)
        } | ConvertTo-Json -Compress
    }
    $pane=((Invoke-BenchHurrDurr pane list | ConvertFrom-Json).result.panes | Select-Object -First 1).pane_id
    if(!$pane){throw "No pane"}
    Invoke-BenchHurrDurr pane split $pane --direction right --focus | Out-Null
    Invoke-BenchHurrDurr pane run $pane 'echo hurrdurr-smoke-123' | Out-Null
    Invoke-BenchHurrDurr pane wait-output $pane --match hurrdurr-smoke-123 --timeout 8000 | Out-Null
    Write-Output 'Split and echo smoke check passed'
    if($Verify){
        if(!$client){throw "Use -Attach with -Verify"}
        Invoke-BenchHurrDurr tab create --workspace w1 --label check --cwd $dir | Out-Null
        $layout=(Invoke-BenchHurrDurr workspace list | ConvertFrom-Json).result.workspaces
        if(($layout | Measure-Object pane_count -Sum).Sum -ne 10){throw 'expected ten panes'}
        if(($layout | Measure-Object tab_count -Sum).Sum -ne 9){throw 'expected nine tabs'}
        # Simulate closing the terminal without sending a server shutdown.
        $client.Kill()
        if(!$client.WaitForExit(5000)){throw "Client did not exit"}
        Set-Content "$dir\probe.txt" "detached-$name" -Encoding ascii
        Invoke-BenchHurrDurr pane run $pane 'cmd.exe /d /c type probe.txt' | Out-Null
        Invoke-BenchHurrDurr pane wait-output $pane --match "detached-$name" --source recent --timeout 8000 | Out-Null
        $client=Start-Process $Exe -ArgumentList "--session $name" -WorkingDirectory $dir -WindowStyle Hidden -PassThru
        Start-Sleep -Seconds 2
        if($client.HasExited){throw "Reattach failed"}
        $again=(Invoke-BenchHurrDurr workspace list | ConvertFrom-Json).result.workspaces
        if(Compare-Object $layout $again -Property workspace_id,pane_count,tab_count){throw "Layout changed"}
        Invoke-BenchHurrDurr agent list | Out-Null
        Write-Output 'Tab, detached output, reattach and layout checks passed'
    }
} finally {
    if(!$server.HasExited){
        & $Exe --session $name server stop | Out-Null
        if(!$server.WaitForExit(5000)){$server.Kill()}
    }
    if($client -and !$client.WaitForExit(5000)){$client.Kill()}
}
