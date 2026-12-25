use volume_tools_router::{RouteReadiness, RouterDsp, enumerate_render_endpoints, plan_route};

fn self_test() -> Result<(), String> {
    let mut dsp = RouterDsp::new(48_000.0, 200, true);
    let mut impulse = vec![0.0_f32; 8192];
    impulse[0] = 0.1;
    let report = dsp.process_interleaved(&mut impulse, 2);
    let peak = impulse
        .iter()
        .copied()
        .map(f32::abs)
        .fold(0.0_f32, f32::max);
    let energy: f32 = impulse.iter().skip(2).map(|sample| sample.abs()).sum();
    if report.status != 0 || peak <= 0.1 || energy <= 0.0001 {
        return Err(format!(
            "DSP validation failed (status={}, peak={peak}, spatial_tail={energy})",
            report.status
        ));
    }

    let mut in_7_1 = vec![0.0_f32; 512 * 8];
    in_7_1[6] = 0.2; // discrete Side-Left (-100 deg) impulse
    let mut out_stereo = Vec::new();
    let report_7_1 = dsp.process_7_1_to_stereo(&mut in_7_1, &mut out_stereo);
    let peak_7_1 = out_stereo
        .iter()
        .copied()
        .map(f32::abs)
        .fold(0.0_f32, f32::max);
    if report_7_1.status != 0 || out_stereo.len() != 512 * 2 || peak_7_1 <= 0.05 {
        return Err(format!(
            "7.1 HRIR validation failed (status={}, peak={peak_7_1})",
            report_7_1.status
        ));
    }
    println!(
        "DSP OK: boost=200%, 3D/echo tail={energy:.6}, peak={peak:.6}, 7.1-HRIR peak={peak_7_1:.6}"
    );
    drop(dsp);
    #[cfg(windows)]
    println!("{}", volume_tools_router::diagnostics::raw_output_check()?);
    Ok(())
}

fn probe() -> Result<(), String> {
    let endpoints = enumerate_render_endpoints()?;
    println!("Active Windows render endpoints: {}", endpoints.len());
    for endpoint in &endpoints {
        println!(
            "- {}{}{}",
            endpoint.id,
            if endpoint.is_default {
                " [default]"
            } else {
                ""
            },
            if endpoint.is_virtual {
                " [Volume Tools virtual]"
            } else {
                ""
            }
        );
    }
    match plan_route(&endpoints) {
        RouteReadiness::Ready(plan) => println!(
            "Route ready: virtual capture={} -> physical render={}",
            plan.capture_endpoint_id, plan.render_endpoint_id
        ),
        RouteReadiness::VirtualDriverMissing => {
            #[cfg(windows)]
            println!("Route blocked: {}", volume_tools_router::route_diagnostic());
            #[cfg(not(windows))]
            println!("Route blocked: Windows audio is unavailable.");
        }
        RouteReadiness::PhysicalOutputMissing => {
            println!("Route blocked: no safe physical output is available.")
        }
    }
    Ok(())
}

fn main() {
    let mut args = std::env::args().skip(1);
    let result = match args.next().as_deref() {
        Some("--self-test") => self_test(),
        #[cfg(windows)]
        Some("--check-effects") => volume_tools_router::diagnostics::system_audio_check().map(|s| println!("{s}")),
        #[cfg(windows)]
        Some("--spatial-probe") => volume_tools_router::spatial::probe().map(|s| println!("{s}")),
        #[cfg(windows)]
        Some("--benchmark") => volume_tools_router::diagnostics::benchmark().map(|s| println!("{s}")),
        Some("--probe") | None => probe(),
        #[cfg(target_os = "windows")]
        Some("--capture-check") => {
            let mode = args.next();
            volume_tools_router::check_application_capture(
                mode.as_deref() == Some("--physical"),
                mode.as_deref() == Some("--7.1"),
            )
        }
        #[cfg(target_os = "windows")]
        Some("--shutdown") => volume_tools_router::request_router_shutdown(),
        #[cfg(target_os = "windows")]
        Some("--route") => args
            .next()
            .ok_or_else(|| "--route requires the physical endpoint ID".to_owned())
            .and_then(|endpoint_id| volume_tools_router::run_live_route(&endpoint_id)),
        #[cfg(target_os = "windows")]
        Some("--route-auto") => volume_tools_router::run_live_route_auto(),
        #[cfg(target_os = "windows")]
        Some("--restore-default") => volume_tools_router::restore_physical_default(),
        Some(other) => Err(format!(
            "unknown option: {other}; use --probe, --self-test, --route-auto, --restore-default or --route <physical-id>"
        )),
    };
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
