param([switch]$Private,[int]$Port=0,[ValidatePattern("^[a-z0-9]+$")][string]$Key="b"+[guid]::NewGuid().ToString("N"),[switch]$ExpectSaved)
$ErrorActionPreference='Stop'
. "$PSScriptRoot/window.ps1"
$server=[Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,$Port)
$server.Start()
$port=$server.LocalEndpoint.Port
$timer=[Diagnostics.Stopwatch]::StartNew()
$h=[IntPtr]::Zero
$p=Start-Process "$PSScriptRoot/../dist/Bedrock/Bedrock.exe" -ArgumentList $(if($Private){"private"}else{"normal"}) -PassThru
try{
    if(!$p.WaitForInputIdle(10000)){throw 'Startup timeout'}
    $p.Refresh()
    $h=[Frame]::ForProcess($p.Id)
    $ms=$timer.ElapsedMilliseconds
    for($retry=0;!$h.ToInt64() -and $retry -lt 100;$retry++){
        Start-Sleep -Milliseconds 40
        $p.Refresh();$h=[Frame]::ForProcess($p.Id)
    }
    if(!$h.ToInt64()){throw 'Missing main window'}
    Start-Sleep 2
    $p.Refresh()
    if(Get-CimInstance Win32_Process -Filter "ParentProcessId=$($p.Id)"){throw 'Unexpected blank child'}
    "Input idle ms $ms blank private $($p.PrivateMemorySize64) working set $($p.WorkingSet64)"
    $edit=[Frame]::GetDlgItem($h,10)
    [void][Frame]::SendMessage($edit,12,[IntPtr]::Zero,"http://127.0.0.1:$port/")
    $timer.Restart()
    [void][Frame]::PostMessage($edit,258,13,0)
    $client=$server.AcceptTcpClientAsync()
    if(!$client.Wait(15000)){throw 'No request'}
    "First TCP ms $($timer.ElapsedMilliseconds)"
    $body="<title>Fixture</title><script>let k='$Key',v=localStorage[k]||'empty',c=document.cookie.includes(k+'=1');localStorage[k]='saved';document.cookie=k+'=1; Max-Age=120; SameSite=Strict';fetch('/ready/'+v+'/'+c)</script>"
    $raw=[Text.Encoding]::ASCII.GetBytes("HTTP/1.1 200 OK`r`nContent-Type: text/html`r`nConnection: close`r`nContent-Length: $($body.Length)`r`n`r`n$body")
    $clients=[Collections.Generic.List[Net.Sockets.TcpClient]]::new()
    $clients.Add($client.Result)
    $line=$null
    $deadline=$timer.ElapsedMilliseconds+12000
    try{
        while(!$line -and $timer.ElapsedMilliseconds -lt $deadline){
            while($server.Pending()){$clients.Add($server.AcceptTcpClient())}
            foreach($conn in $clients.ToArray()){
                if(!$conn.Available){continue}
                $stream=$conn.GetStream()
                $stream.ReadTimeout=2000
                $reader=[IO.StreamReader]::new($stream)
                $request=$reader.ReadLine()
                while($reader.ReadLine()){}
                if($request -like 'GET / HTTP/*'){
                    $stream.Write($raw,0,$raw.Length)
                }else{
                    $reply=[Text.Encoding]::ASCII.GetBytes("HTTP/1.1 204 No Content`r`nConnection: close`r`n`r`n")
                    $stream.Write($reply,0,$reply.Length)
                    if($request -like 'GET /ready/*'){$line=$request}
                }
                $conn.Close()
                [void]$clients.Remove($conn)
            }
            if(!$line){[Threading.Thread]::Sleep(2)}
        }
        if(!$line){throw "Page script timeout after HTTP request processing"}
    }finally{foreach($conn in $clients){$conn.Close()}}
    $expected=if($ExpectSaved){"saved/true"}else{"empty/false"}
    if(!$line.StartsWith("GET /ready/$expected ")){throw "Storage isolation failed"}
    "Page JS ms $($timer.ElapsedMilliseconds)"
    Start-Sleep 2
    & "$PSScriptRoot/tokens.ps1" $p.Id
    $tree=Get-CimInstance Win32_Process -Filter "ProcessId=$($p.Id) OR ParentProcessId=$($p.Id)" -Property PrivatePageCount
    "Host plus direct children private bytes $(($tree|Measure-Object PrivatePageCount -Sum).Sum)"
}finally{
    $server.Stop()
    if(!$p.HasExited){[void][Frame]::PostMessage($h,16,0,0)}
    if(!$p.WaitForExit(10000)){
        if(!$p.HasExited -and !(Get-CimInstance Win32_Process -Filter "ParentProcessId=$($p.Id)")){$p.Kill()}
        throw "Shutdown timeout $($p.Id)"
    }
    if($p.ExitCode){throw "Exit $($p.ExitCode)"}
    if($Private){Start-Sleep -Milliseconds 500}
    if(Get-CimInstance Win32_Process -Filter "ParentProcessId=$($p.Id)"){throw 'Child survived shutdown'}
}
