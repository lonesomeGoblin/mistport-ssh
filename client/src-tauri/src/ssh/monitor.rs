//! Read-only telemetry on a short-lived SSH exec channel. The remote host
//! controls all output. Only bounded, typed fields cross the IPC boundary.
use super::{
    AppError,
    pty::{Purpose, SessionChannel, Sessions, success},
    valid_id, verified_app,
};
use russh::{ChannelMsg, client};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tauri::{Manager, WebviewWindow};
use tokio::time::timeout;

#[cfg(test)]
mod tests;

const MAX_BYTES: usize = 8192;
const MAX_PROCESSES: usize = 10;
const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

// No PTY, shell input or user interpolation. Restrict ps to executable names,
// never arguments, users or environment. Missing probes produce no row.
// Linux guest ticks are already included in user/nice; send only fields 1..8.
const COMMAND: &str = r#"PATH=/usr/bin:/bin
LC_ALL=C
export PATH LC_ALL
[ "$(uname -s)" = Linux ] || exit 69
{
printf '%s\n' MISTPORT_MONITOR_V1
awk '$1=="cpu" && NF>=9 {print "cpu",$2,$3,$4,$5,$6,$7,$8,$9;exit}' /proc/stat
awk '$1=="MemTotal:"{t=$2} $1=="MemAvailable:"{a=$2} END{if(t!="" && a!="") print "mem",t,a}' /proc/meminfo
df -Pk / | awk 'NR==2 && $2~/^[0-9]+$/ && $3~/^[0-9]+$/ {print "disk",$2,$3}'
awk 'NR>2 {sub(/:/,": ")} $1!="lo:" && $1~/:$/ && $2~/^[0-9]+$/ && $10~/^[0-9]+$/ {r+=$2;t+=$10;n++} END{if(n && r<9007199254740992 && t<9007199254740992) printf "net %.0f %.0f\n",r,t}' /proc/net/dev
awk 'NR==1{print "uptime",$1}' /proc/uptime
awk 'NR==1 && $1~/^[a-zA-Z0-9._+-]+$/ {print "kernel",$1}' /proc/sys/kernel/osrelease
if command -v nvidia-smi >/dev/null && command -v timeout >/dev/null; then
    timeout 2 nvidia-smi --query-gpu=utilization.gpu --format=csv,noheader,nounits
else
    cat /sys/class/drm/card[0-9]*/device/gpu_busy_percent
fi | awk 'NF==1 && $1~/^[0-9]+$/ && $1<=100 {total+=$1;n++} END{if(n) printf "gpu %.1f\n",total/n}'
ps -eo pid=,pcpu=,rss=,comm= --sort=-pcpu | awk 'NF==4 && $1~/^[0-9]+$/ && $2~/^[0-9]+[.]?[0-9]*$/ && $3~/^[0-9]+$/ && $4~/^[a-zA-Z0-9._:+-]+$/ {print "proc",$1,$2,$3,$4;if(++n==10)exit}'
printf '%s\n' END
} 2>/dev/null"#;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Request {
    request_id: String,
    session_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Response {
    request_id: String,
    session_id: String,
    sample: Sample,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Sample {
    cpu_total: Option<u64>,
    cpu_idle: Option<u64>,
    mem_total: Option<u64>,
    mem_available: Option<u64>,
    disk_total: Option<u64>,
    disk_used: Option<u64>,
    rx: Option<u64>,
    tx: Option<u64>,
    gpu: Option<f64>,
    uptime: Option<f64>,
    kernel: Option<String>,
    processes: Vec<Process>,
}

#[derive(Serialize)]
struct Process {
    pid: u32,
    name: String,
    cpu: f64,
    memory: u64,
}

#[derive(Debug, PartialEq, Eq)]
enum Fault {
    Invalid,
    Unavailable,
    Unsupported,
    Timeout,
    Protocol,
}

impl Fault {
    fn error(self, id: &str) -> AppError {
        let (code, retryable, safe_message) = match self {
            Self::Invalid => ("invalid", false, "监控请求无效"),
            Self::Unavailable => ("unavailable", true, "监控通道忙或连接已关闭"),
            Self::Unsupported => ("unsupported", false, "主机不支持只读监控或无采集权限"),
            Self::Timeout => ("timeout", true, "监控采样超时"),
            Self::Protocol => ("protocol", false, "监控数据不完整或超出限制"),
        };
        AppError {
            code,
            retryable,
            safe_message,
            request_id: if valid_id(id) {
                id.to_owned()
            } else {
                String::new()
            },
        }
    }
}

fn number(s: &str) -> Result<u64, Fault> {
    if !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Fault::Protocol);
    }
    s.parse()
        .ok()
        .filter(|&v| v <= MAX_SAFE_INTEGER)
        .ok_or(Fault::Protocol)
}

fn decimal(s: &str) -> Result<f64, Fault> {
    let (whole, frac) = s.split_once('.').unwrap_or((s, "0"));
    number(whole)?;
    if frac.is_empty() || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Fault::Protocol);
    }
    s.parse().map_err(|_| Fault::Protocol)
}

fn label(s: &str) -> Result<String, Fault> {
    if s.is_empty()
        || s.len() > 64
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:+-".contains(&b))
    {
        return Err(Fault::Protocol);
    }
    Ok(s.to_owned())
}

fn capacity(total: &str, part: &str) -> Result<(Option<u64>, Option<u64>), Fault> {
    let (total, part) = (number(total)?, number(part)?);
    if total == 0 || part > total {
        return Err(Fault::Protocol);
    }
    Ok((Some(total), Some(part)))
}

fn parse(data: &[u8]) -> Result<Sample, Fault> {
    let mut sample = Sample::default();
    let mut lines = std::str::from_utf8(data)
        .map_err(|_| Fault::Protocol)?
        .lines();
    if lines.next() != Some("MISTPORT_MONITOR_V1") || lines.next_back() != Some("END") {
        return Err(Fault::Protocol);
    }
    let mut seen = false;
    for line in lines {
        seen = true;
        let fields: Vec<_> = line.split(' ').collect();
        match fields.as_slice() {
            ["cpu", ticks @ ..] if ticks.len() == 8 && sample.cpu_total.is_none() => {
                let mut total = 0;
                let mut idle = 0;
                for (i, tick) in ticks.iter().enumerate() {
                    let value = number(tick)?;
                    total += value;
                    if matches!(i, 3 | 4) {
                        idle += value
                    }
                }
                if total > MAX_SAFE_INTEGER {
                    return Err(Fault::Protocol);
                }
                sample.cpu_total = Some(total);
                sample.cpu_idle = Some(idle);
            }
            ["mem", total, available] if sample.mem_total.is_none() => {
                (sample.mem_total, sample.mem_available) = capacity(total, available)?;
            }
            ["disk", total, used] if sample.disk_total.is_none() => {
                (sample.disk_total, sample.disk_used) = capacity(total, used)?;
            }
            ["net", rx, tx] if sample.rx.is_none() => {
                sample.rx = Some(number(rx)?);
                sample.tx = Some(number(tx)?);
            }
            ["gpu", value] if sample.gpu.is_none() => {
                let percent = decimal(value)?;
                if percent > 100.0 {
                    return Err(Fault::Protocol);
                }
                sample.gpu = Some(percent);
            }
            ["uptime", seconds] if sample.uptime.is_none() => {
                sample.uptime = Some(decimal(seconds)?);
            }
            ["kernel", release] if sample.kernel.is_none() => sample.kernel = Some(label(release)?),
            ["proc", pid, cpu, rss, name] if sample.processes.len() < MAX_PROCESSES => {
                let pid = u32::try_from(number(pid)?).map_err(|_| Fault::Protocol)?;
                if pid == 0 || sample.processes.iter().any(|p| p.pid == pid) {
                    return Err(Fault::Protocol);
                }
                sample.processes.push(Process {
                    pid,
                    name: label(name)?,
                    cpu: decimal(cpu)?,
                    memory: number(rss)?,
                });
            }
            _ => return Err(Fault::Protocol),
        }
    }
    if !seen {
        return Err(Fault::Unsupported);
    }
    Ok(sample)
}

#[derive(Default)]
struct Output {
    bytes: Vec<u8>,
    received: usize,
    eof: bool,
    exited: bool,
}

impl Output {
    fn receive(&mut self, msg: ChannelMsg) -> Result<(), Fault> {
        match msg {
            ChannelMsg::Data { data } if !self.eof => {
                self.account(data.len())?;
                self.bytes.extend_from_slice(&data);
            }
            ChannelMsg::ExtendedData { data, .. } if !self.eof => self.account(data.len())?,
            ChannelMsg::Eof if !self.eof => self.eof = true,
            ChannelMsg::ExitStatus { exit_status: 0 } if !self.exited => self.exited = true,
            ChannelMsg::ExitStatus { .. } | ChannelMsg::ExitSignal { .. } | ChannelMsg::Failure => {
                return Err(Fault::Unsupported);
            }
            ChannelMsg::WindowAdjusted { .. } => {}
            _ => return Err(Fault::Protocol),
        }
        Ok(())
    }

    fn account(&mut self, count: usize) -> Result<(), Fault> {
        if count > MAX_BYTES - self.received {
            return Err(Fault::Protocol);
        }
        self.received += count;
        Ok(())
    }

    fn finish(self) -> Result<Sample, Fault> {
        if !self.exited {
            return Err(Fault::Protocol);
        }
        parse(&self.bytes)
    }
}

async fn collect(channel: &mut russh::Channel<client::Msg>) -> Result<Sample, Fault> {
    channel
        .exec(true, COMMAND)
        .await
        .map_err(|_| Fault::Unavailable)?;
    success(channel).await.map_err(|_| Fault::Unsupported)?;
    let mut output = Output::default();
    while let Some(message) = channel.wait().await {
        if matches!(message, ChannelMsg::Close) {
            break;
        }
        output.receive(message)?;
        if output.eof && output.exited {
            break;
        }
    }
    output.finish()
}

async fn read(pool: &Sessions, id: &str) -> Result<Sample, Fault> {
    let reservation = pool
        .open_channel(id, Purpose::Monitor)
        .await
        .map_err(|_| Fault::Unavailable)?;
    read_channel(reservation, Duration::from_secs(6)).await
}

async fn read_channel(reservation: SessionChannel, deadline: Duration) -> Result<Sample, Fault> {
    let SessionChannel {
        mut channel,
        mut stop,
        permit: _permit,
    } = reservation;
    let result = tokio::select! {
        biased;
        _=stop.changed()=>Err(Fault::Unavailable),
        response=timeout(deadline,collect(&mut channel))=>response.unwrap_or(Err(Fault::Timeout)),
    };
    let _ = timeout(Duration::from_secs(1), channel.close()).await;
    result
}

#[tauri::command]
pub(crate) async fn monitor_read(
    window: WebviewWindow,
    request: Request,
) -> Result<Response, AppError> {
    let id = &request.request_id;
    let app = verified_app(&window).map_err(|_| Fault::Invalid.error(id))?;
    if !valid_id(id) || !valid_id(&request.session_id) {
        return Err(Fault::Invalid.error(id));
    }
    let sample = read(&app.state::<Sessions>(), &request.session_id)
        .await
        .map_err(|e| e.error(id))?;
    Ok(Response {
        request_id: request.request_id,
        session_id: request.session_id,
        sample,
    })
}
