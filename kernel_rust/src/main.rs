use ifay_kernel::kernel::abi::{CayleyTableMode, ExtendedInitRequest, RuntimeProblemProfile};
use ifay_kernel::kernel::core::{GlobalOperator, KernelCore, KernelCoreConfig, RuntimeProfile};
use ifay_kernel::kernel::host::HostPolicyProfile;
use ifay_kernel::kernel::security::Capability;
use ifay_kernel::kernel::syscalls::SyscallRequest;
use serde_json::json;
use std::collections::HashSet;
use std::env;

fn main() {
    let raw_args: Vec<String> = env::args().collect();
    let profile = raw_args
        .windows(2)
        .find(|pair| pair[0] == "--profile")
        .and_then(|pair| RuntimeProfile::parse(&pair[1]))
        .unwrap_or(RuntimeProfile::Dev);

    let mut args = vec![raw_args[0].clone()];
    let mut idx = 1usize;
    while idx < raw_args.len() {
        if raw_args[idx] == "--profile" {
            idx = (idx + 2).min(raw_args.len());
            continue;
        }
        args.push(raw_args[idx].clone());
        idx += 1;
    }

    let config = KernelCoreConfig::for_profile(profile);
    let kernel = KernelCore::bootstrap(config).expect("kernel bootstrap failed");
    kernel.control_plane().reload_policy_defaults();

    if args.len() <= 1 {
        let status = kernel.control_plane().status();
        println!("ifay kernel running: {}", status.runtime_name);
        println!("usage: ifay_kernel [--profile dev|analysis|backtest|prod] ops <aggregate|diff|runtime|scheduler|security|abi|compiler|numeric|global|planner-panel|temporal-panel|cayley-panel|planner|temporal|cayley|tensor|recovery|audit|host|compact-v2|diag>");
        println!("numeric tuning: ifay_kernel ops numeric <panel|set-trace-precision|set-op-floor|set-hard-limit> ...");
        println!("global ops: ifay_kernel ops global <panel|apply|set-default|reset> ...");
        println!("planner ops: ifay_kernel ops planner <plan|init-extended> ...");
        println!("temporal ops: ifay_kernel ops temporal query <session_handle> <timestamp>");
        println!("cayley ops: ifay_kernel ops cayley generate <mode:0|1> <depth> <shift_k> [max_cells]");
        println!("tensor ops: ifay_kernel ops tensor <pack|unpack> ...");
        return;
    }

    if args[1] == "ops" {
        let cmd = args.get(2).map(String::as_str).unwrap_or("aggregate");
        match cmd {
            "aggregate" => {
                let payload = kernel
                    .control_plane()
                    .aggregate_snapshot(64, 32, 64)
                    .expect("aggregate snapshot failed");
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).expect("json serialization failed")
                );
            }
            "diff" => {
                let payload = kernel
                    .control_plane()
                    .diff_snapshot(64, 32, 64)
                    .expect("diff snapshot failed");
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).expect("json serialization failed")
                );
            }
            "runtime" => {
                let payload = kernel.control_plane().runtime_health_panel();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).expect("json serialization failed")
                );
            }
            "scheduler" => {
                let payload = kernel.control_plane().scheduler_panel(64);
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).expect("json serialization failed")
                );
            }
            "security" => {
                let payload = kernel.control_plane().security_syscall_panel();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).expect("json serialization failed")
                );
            }
            "abi" => {
                let payload = kernel.control_plane().abi_execution_panel();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).expect("json serialization failed")
                );
            }
            "compiler" => {
                let payload = kernel.control_plane().compiler_panel();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).expect("json serialization failed")
                );
            }
            "numeric" => {
                let numeric_cmd = args.get(3).map(String::as_str).unwrap_or("panel");
                match numeric_cmd {
                    "panel" => {
                        let payload = kernel.control_plane().numeric_panel();
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&payload).expect("json serialization failed")
                        );
                    }
                    "set-trace-precision" => {
                        let trace_id = args
                            .get(4)
                            .and_then(|s| s.parse::<u64>().ok())
                            .expect("usage: ifay_kernel ops numeric set-trace-precision <trace_id> <precision_digits>");
                        let precision_digits = args
                            .get(5)
                            .and_then(|s| s.parse::<u32>().ok())
                            .expect("usage: ifay_kernel ops numeric set-trace-precision <trace_id> <precision_digits>");
                        kernel.set_trace_precision_override(trace_id, precision_digits);
                        let payload = kernel.control_plane().numeric_panel();
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&payload).expect("json serialization failed")
                        );
                    }
                    "set-op-floor" => {
                        let op_code = args
                            .get(4)
                            .and_then(|s| s.parse::<u16>().ok())
                            .expect("usage: ifay_kernel ops numeric set-op-floor <op_code> <precision_digits>");
                        let precision_digits = args
                            .get(5)
                            .and_then(|s| s.parse::<u32>().ok())
                            .expect("usage: ifay_kernel ops numeric set-op-floor <op_code> <precision_digits>");
                        kernel.set_op_precision_floor(op_code, precision_digits);
                        let payload = kernel.control_plane().numeric_panel();
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&payload).expect("json serialization failed")
                        );
                    }
                    "set-hard-limit" => {
                        let hard_op_limit = args
                            .get(4)
                            .and_then(|s| s.parse::<u32>().ok())
                            .expect("usage: ifay_kernel ops numeric set-hard-limit <hard_op_limit>");
                        kernel.set_precision_hard_limit(hard_op_limit);
                        let payload = kernel.control_plane().numeric_panel();
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&payload).expect("json serialization failed")
                        );
                    }
                    _ => {
                        eprintln!(
                            "usage: ifay_kernel ops numeric <panel|set-trace-precision|set-op-floor|set-hard-limit> ..."
                        );
                        std::process::exit(2);
                    }
                }
            }
            "global" => {
                let global_cmd = args.get(3).map(String::as_str).unwrap_or("panel");
                match global_cmd {
                    "panel" => {
                        let payload = kernel.control_plane().global_operations_panel();
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&payload).expect("json serialization failed")
                        );
                    }
                    "apply" => {
                        let op_name = args
                            .get(4)
                            .map(String::as_str)
                            .expect("usage: ifay_kernel ops global apply <derivative|integration|persistence|relational_map> [param]");
                        let op = GlobalOperator::parse(op_name)
                            .expect("invalid global op; use derivative|integration|persistence|relational_map");
                        let param = args.get(5).and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
                        kernel.apply_global_operation_once(op, param);
                        let payload = kernel.control_plane().global_operations_panel();
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&payload).expect("json serialization failed")
                        );
                    }
                    "set-default" => {
                        let op_name = args
                            .get(4)
                            .map(String::as_str)
                            .expect("usage: ifay_kernel ops global set-default <derivative|integration|persistence|relational_map> [param]");
                        let op = GlobalOperator::parse(op_name)
                            .expect("invalid global op; use derivative|integration|persistence|relational_map");
                        let param = args.get(5).and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
                        kernel.set_default_global_operation(op, param);
                        let payload = kernel.control_plane().global_operations_panel();
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&payload).expect("json serialization failed")
                        );
                    }
                    "reset" => {
                        kernel.reset_global_operation_policy();
                        let payload = kernel.control_plane().global_operations_panel();
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&payload).expect("json serialization failed")
                        );
                    }
                    _ => {
                        eprintln!(
                            "usage: ifay_kernel ops global <panel|apply|set-default|reset> ..."
                        );
                        std::process::exit(2);
                    }
                }
            }
            "planner-panel" => {
                let payload = kernel.control_plane().planner_panel();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).expect("json serialization failed")
                );
            }
            "temporal-panel" => {
                let payload = kernel.control_plane().temporal_query_panel();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).expect("json serialization failed")
                );
            }
            "cayley-panel" => {
                let payload = kernel.control_plane().cayley_panel();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).expect("json serialization failed")
                );
            }
            "planner" => {
                let mut caps = HashSet::new();
                caps.insert(Capability::KernelAdmin);
                let actor = kernel.create_process("cli-admin", "planner", caps, 255);

                let planner_cmd = args.get(3).map(String::as_str).unwrap_or("plan");
                match planner_cmd {
                    "plan" => {
                        let profile_code = args
                            .get(4)
                            .and_then(|s| s.parse::<u8>().ok())
                            .expect("usage: ifay_kernel ops planner plan <profile_code:0..4> [base_param]");
                        let profile = RuntimeProblemProfile::from_code(profile_code)
                            .expect("invalid profile code; use 0..4");
                        let base_param = args.get(5).and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
                        let plan = kernel
                            .control_plane()
                            .abi_execution_panel();
                        let _ = plan;
                        let payload = kernel
                            .mediate_syscall(SyscallRequest {
                                pid: actor.pid,
                                name: "kernel.profile.plan".to_string(),
                                args: vec![json!(profile.code()), json!(base_param)],
                            })
                            .expect("planner syscall failed");
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&payload.value).expect("json serialization failed")
                        );
                    }
                    "init-extended" => {
                        let profile_code = args
                            .get(4)
                            .and_then(|s| s.parse::<u8>().ok())
                            .expect("usage: ifay_kernel ops planner init-extended <profile_code> <shift_k> <depth> [base_param] [timestamp] [count] [op_stride]");
                        let profile = RuntimeProblemProfile::from_code(profile_code)
                            .expect("invalid profile code; use 0..4");
                        let shift_k = args.get(5).and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
                        let depth = args.get(6).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
                        let base_param = args.get(7).and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
                        let timestamp = args.get(8).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
                        let count = args.get(9).and_then(|s| s.parse::<usize>().ok()).unwrap_or(256);
                        let op_stride = args.get(10).and_then(|s| s.parse::<usize>().ok()).unwrap_or(64);
                        let plans = kernel
                            .initialize_extended_container_plans(ExtendedInitRequest {
                                profile,
                                shift_k,
                                depth,
                                base_param,
                                timestamp,
                                count,
                                op_stride,
                            })
                            .expect("extended init failed");
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&plans).expect("json serialization failed")
                        );
                    }
                    _ => {
                        eprintln!("usage: ifay_kernel ops planner <plan|init-extended> ...");
                        std::process::exit(2);
                    }
                }
            }
            "temporal" => {
                let temporal_cmd = args.get(3).map(String::as_str).unwrap_or("query");
                match temporal_cmd {
                    "query" => {
                        let handle = args
                            .get(4)
                            .and_then(|s| s.parse::<u64>().ok())
                            .expect("usage: ifay_kernel ops temporal query <session_handle> <timestamp>");
                        let ts = args
                            .get(5)
                            .and_then(|s| s.parse::<u64>().ok())
                            .expect("usage: ifay_kernel ops temporal query <session_handle> <timestamp>");
                        let payload = kernel
                            .query_session_state_at_or_before(ifay_kernel::kernel::abi::SessionHandle(handle), ts)
                            .expect("temporal query failed");
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&payload).expect("json serialization failed")
                        );
                    }
                    _ => {
                        eprintln!("usage: ifay_kernel ops temporal query <session_handle> <timestamp>");
                        std::process::exit(2);
                    }
                }
            }
            "cayley" => {
                let cayley_cmd = args.get(3).map(String::as_str).unwrap_or("generate");
                match cayley_cmd {
                    "generate" => {
                        let mode_code = args
                            .get(4)
                            .and_then(|s| s.parse::<u8>().ok())
                            .expect("usage: ifay_kernel ops cayley generate <mode:0|1> <depth> <shift_k> [max_cells]");
                        let mode = match mode_code {
                            0 => CayleyTableMode::Extended256,
                            1 => CayleyTableMode::FullShift2048,
                            _ => panic!("invalid mode; use 0 or 1"),
                        };
                        let depth = args.get(5).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
                        let shift_k = args.get(6).and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
                        let max_cells = args
                            .get(7)
                            .and_then(|s| s.parse::<usize>().ok())
                            .unwrap_or(2048 * 2048);
                        let payload = kernel
                            .generate_cayley_table(mode, depth, shift_k, max_cells)
                            .expect("cayley generation failed");
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&payload).expect("json serialization failed")
                        );
                    }
                    _ => {
                        eprintln!("usage: ifay_kernel ops cayley generate <mode:0|1> <depth> <shift_k> [max_cells]");
                        std::process::exit(2);
                    }
                }
            }
            "tensor" => {
                let tensor_cmd = args.get(3).map(String::as_str).unwrap_or("pack");
                match tensor_cmd {
                    "pack" => {
                        if args.len() < 12 {
                            eprintln!("usage: ifay_kernel ops tensor pack <b0> <b1> <b2> <b3> <b4> <b5> <b6> <b7>");
                            std::process::exit(2);
                        }
                        let mut bits = [0u8; 8];
                        for (idx, slot) in bits.iter_mut().enumerate() {
                            *slot = args
                                .get(4 + idx)
                                .and_then(|s| s.parse::<u8>().ok())
                                .expect("bits must be integers");
                        }
                        let packed = kernel.pack_bits4x2_to_u8(bits).expect("pack failed");
                        println!("{}", packed);
                    }
                    "unpack" => {
                        let packed = args
                            .get(4)
                            .and_then(|s| s.parse::<u8>().ok())
                            .expect("usage: ifay_kernel ops tensor unpack <packed_u8>");
                        let bits = kernel.unpack_u8_to_bits4x2(packed).expect("unpack failed");
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&bits).expect("json serialization failed")
                        );
                    }
                    _ => {
                        eprintln!("usage: ifay_kernel ops tensor <pack|unpack> ...");
                        std::process::exit(2);
                    }
                }
            }
            "recovery" => {
                let payload = kernel
                    .control_plane()
                    .recovery_panel()
                    .expect("recovery panel failed");
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).expect("json serialization failed")
                );
            }
            "audit" => {
                let payload = kernel
                    .control_plane()
                    .audit_panel(32, 64)
                    .expect("audit panel failed");
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).expect("json serialization failed")
                );
            }
            "host" => {
                let mut caps = HashSet::new();
                caps.insert(Capability::Process);
                caps.insert(Capability::KernelAdmin);
                let actor = kernel.create_process("cli-admin", "host", caps, 255);

                let host_cmd = args.get(3).map(String::as_str).unwrap_or("panel");
                match host_cmd {
                    "panel" => {
                        let payload = kernel
                            .control_plane()
                            .host_panel(64, 64)
                            .expect("host panel failed");
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&payload).expect("json serialization failed")
                        );
                    }
                    "policy" => {
                        let scope = args.get(4).map(String::as_str).unwrap_or("");
                        let enabled = args
                            .get(5)
                            .map(|v| matches!(v.as_str(), "on" | "true" | "1"))
                            .unwrap_or(false);

                        match scope {
                            "readonly" => kernel.enable_host_readonly(enabled),
                            "control" => kernel.enable_host_control(enabled),
                            _ => {
                                eprintln!("usage: ifay_kernel ops host policy <readonly|control> <on|off>");
                                std::process::exit(2);
                            }
                        }

                        let payload = kernel
                            .control_plane()
                            .host_panel(16, 32)
                            .expect("host panel failed");
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&payload).expect("json serialization failed")
                        );
                    }
                    "profile" => {
                        let profile_name = args.get(4).map(String::as_str).unwrap_or("prod");
                        let profile = HostPolicyProfile::parse(profile_name)
                            .expect("usage: ifay_kernel ops host profile <dev|ci|prod>");
                        kernel.apply_host_policy_profile(profile);
                        let payload = kernel
                            .control_plane()
                            .host_panel(16, 32)
                            .expect("host panel failed");
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&payload).expect("json serialization failed")
                        );
                    }
                    "allow-bin" => {
                        let executable = args.get(4).cloned().unwrap_or_default();
                        if executable.is_empty() {
                            eprintln!("usage: ifay_kernel ops host allow-bin <absolute_executable_path>");
                            std::process::exit(2);
                        }
                        kernel.allow_host_spawn_binary(executable);
                        let payload = kernel
                            .control_plane()
                            .host_panel(16, 32)
                            .expect("host panel failed");
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&payload).expect("json serialization failed")
                        );
                    }
                    "allow-prefix" => {
                        let prefix = args.get(4).cloned().unwrap_or_default();
                        if prefix.is_empty() {
                            eprintln!("usage: ifay_kernel ops host allow-prefix <absolute_path_prefix>");
                            std::process::exit(2);
                        }
                        kernel.allow_host_spawn_prefix(prefix);
                        let payload = kernel
                            .control_plane()
                            .host_panel(16, 32)
                            .expect("host panel failed");
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&payload).expect("json serialization failed")
                        );
                    }
                    "allow-workdir-prefix" => {
                        let prefix = args.get(4).cloned().unwrap_or_default();
                        if prefix.is_empty() {
                            eprintln!("usage: ifay_kernel ops host allow-workdir-prefix <absolute_path_prefix>");
                            std::process::exit(2);
                        }
                        kernel.allow_host_working_dir_prefix(prefix);
                        let payload = kernel
                            .control_plane()
                            .host_panel(16, 32)
                            .expect("host panel failed");
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&payload).expect("json serialization failed")
                        );
                    }
                    "allow-env-key" => {
                        let key = args.get(4).cloned().unwrap_or_default();
                        if key.is_empty() {
                            eprintln!("usage: ifay_kernel ops host allow-env-key <ENV_KEY>");
                            std::process::exit(2);
                        }
                        kernel.allow_host_env_key(key);
                        let payload = kernel
                            .control_plane()
                            .host_panel(16, 32)
                            .expect("host panel failed");
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&payload).expect("json serialization failed")
                        );
                    }
                    "list" => {
                        let limit = args
                            .get(4)
                            .and_then(|s| s.parse::<u64>().ok())
                            .unwrap_or(128);
                        let response = kernel
                            .mediate_syscall(SyscallRequest {
                                pid: actor.pid,
                                name: "host.proc.list".to_string(),
                                args: vec![json!(limit)],
                            })
                            .expect("host list syscall failed");
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&response).expect("json serialization failed")
                        );
                    }
                    "inspect" => {
                        let pid = args
                            .get(4)
                            .and_then(|s| s.parse::<u64>().ok())
                            .expect("usage: ifay_kernel ops host inspect <pid>");
                        let response = kernel
                            .mediate_syscall(SyscallRequest {
                                pid: actor.pid,
                                name: "host.proc.inspect".to_string(),
                                args: vec![json!(pid)],
                            })
                            .expect("host inspect syscall failed");
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&response).expect("json serialization failed")
                        );
                    }
                    "spawn" => {
                        let executable = args.get(4).cloned().unwrap_or_default();
                        if executable.is_empty() {
                            eprintln!("usage: ifay_kernel ops host spawn <executable> [args...]");
                            std::process::exit(2);
                        }
                        let process_args = if args.len() > 5 {
                            args[5..].to_vec()
                        } else {
                            Vec::new()
                        };
                        let request = json!({
                            "executable": executable,
                            "args": process_args,
                            "working_dir": serde_json::Value::Null,
                            "env": {},
                            "mode": "SyncWait"
                        });
                        let response = kernel
                            .mediate_syscall(SyscallRequest {
                                pid: actor.pid,
                                name: "host.proc.spawn".to_string(),
                                args: vec![request],
                            })
                            .expect("host spawn syscall failed");
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&response).expect("json serialization failed")
                        );
                    }
                    "spawn-async" => {
                        let executable = args.get(4).cloned().unwrap_or_default();
                        if executable.is_empty() {
                            eprintln!("usage: ifay_kernel ops host spawn-async <executable> [args...]");
                            std::process::exit(2);
                        }
                        let process_args = if args.len() > 5 {
                            args[5..].to_vec()
                        } else {
                            Vec::new()
                        };
                        let request = json!({
                            "executable": executable,
                            "args": process_args,
                            "working_dir": serde_json::Value::Null,
                            "env": {},
                            "mode": "AsyncDetached"
                        });
                        let response = kernel
                            .mediate_syscall(SyscallRequest {
                                pid: actor.pid,
                                name: "host.proc.spawn_async".to_string(),
                                args: vec![request],
                            })
                            .expect("host spawn async syscall failed");
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&response).expect("json serialization failed")
                        );
                    }
                    "terminate" => {
                        let pid = args
                            .get(4)
                            .and_then(|s| s.parse::<u64>().ok())
                            .expect("usage: ifay_kernel ops host terminate <pid>");
                        let response = kernel
                            .mediate_syscall(SyscallRequest {
                                pid: actor.pid,
                                name: "host.proc.terminate".to_string(),
                                args: vec![json!(pid)],
                            })
                            .expect("host terminate syscall failed");
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&response).expect("json serialization failed")
                        );
                    }
                    _ => {
                        eprintln!("unknown host command: {host_cmd}");
                        std::process::exit(2);
                    }
                }
            }
            "compact-v2" => {
                let window_size = args.get(3).and_then(|s| s.parse::<u64>().ok()).unwrap_or(10_000);
                let keep_recent_windows = args.get(4).and_then(|s| s.parse::<u64>().ok()).unwrap_or(3);
                let view_aware = args
                    .get(5)
                    .map(|v| matches!(v.as_str(), "on" | "true" | "1"))
                    .unwrap_or(true);
                kernel
                    .compact_memory_v2(window_size, keep_recent_windows, view_aware)
                    .expect("compaction v2 failed");
                let payload = kernel
                    .control_plane()
                    .recovery_panel()
                    .expect("recovery panel failed");
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).expect("json serialization failed")
                );
            }
            "diag" => {
                let diagnostics = kernel.startup_diagnostics();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&diagnostics).expect("json serialization failed")
                );
            }
            _ => {
                eprintln!("unknown ops command: {cmd}");
                std::process::exit(2);
            }
        }
        return;
    }

    eprintln!("unknown command: {}", args[1]);
    std::process::exit(2);
}
