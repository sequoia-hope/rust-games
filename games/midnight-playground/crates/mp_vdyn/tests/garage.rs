//! Every car in the garage on the rig: the automatic gearbox climbs
//! through the gears without hunting, and a lift mid-shift does not drop a
//! gear.

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use mp_vdyn::Controls;
use mp_vdyn::cars::garage_car;
use mp_vdyn::rig::Rig;

const GARAGE: [(&str, f64); 12] = [
    ("sports", 1350.0),
    ("muscle", 1600.0),
    ("super", 1300.0),
    ("rally", 1250.0),
    ("electric", 1850.0),
    ("firebird", 1510.0),
    ("vr4", 1680.0),
    ("audax", 1660.0),
    ("roadster", 1340.0),
    ("diablo", 1460.0),
    ("cgt", 1380.0),
    ("volt", 1790.0),
];

fn full() -> Controls {
    Controls {
        throttle: 1.0,
        tc: true,
        ..Controls::default()
    }
}

/// Full throttle from rest: the gears only ever go up, and the car passes
/// 200 km/h. (The supercars' `down_rpm` sits above their `launch_rpm`; with
/// the engine falling toward the launch speed through each shift, they
/// dropped back to first the moment every upshift ended and never passed
/// about 85 km/h.)
#[test]
fn full_throttle_climbs_the_gears_without_hunting() {
    for (kind, mass) in GARAGE {
        let mut r = Rig::flat(garage_car(kind, mass));
        let mut downs = 0;
        while r.time() < 30.0 {
            r.step(&full());
            if r.car.engine.as_ref().is_some_and(|e| e.shifted < 0) {
                downs += 1;
            }
        }
        assert_eq!(downs, 0, "{kind}: {downs} downshifts at full throttle");
        let v = r.car.speed() * 3.6;
        assert!(v > 200.0, "{kind}: {v:.0} km/h after 30 s");
    }
}

/// Lifting the throttle right after an upshift at speed keeps the gear:
/// the engine is matched to the new gear, not left falling toward idle.
#[test]
fn a_lift_mid_shift_keeps_the_gear() {
    for (kind, mass) in GARAGE {
        let mut r = Rig::flat(garage_car(kind, mass));
        if r.car.engine.is_none() {
            continue;
        }
        // Up to third and past its upshift.
        while r.car.engine.as_ref().unwrap().gear < 3 && r.time() < 20.0 {
            r.step(&full());
        }
        let gear = r.car.engine.as_ref().unwrap().gear;
        assert_eq!(gear, 3, "{kind} reached third");
        let t0 = r.time();
        while r.time() < t0 + 0.5 {
            r.step(&Controls::default());
            let e = r.car.engine.as_ref().unwrap();
            assert!(
                e.shifted >= 0,
                "{kind}: dropped a gear on a lift at {:.0} km/h",
                r.car.speed() * 3.6
            );
        }
    }
}
