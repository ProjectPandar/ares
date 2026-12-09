use crate::options::InternalBridgeFanSpeed;

use super::CoolingState;

#[derive(Clone, Copy)]
pub(super) struct Config {
    pub(super) overhang: u8,
    pub(super) internal_bridge: InternalBridgeFanSpeed,
}

#[derive(Default)]
pub(super) struct Requests {
    active: [bool; 2],
    enabled: [bool; 2],
    speeds: [u8; 2],
}

impl Requests {
    pub(super) fn change_tool(
        &mut self,
        cooling: &CoolingState,
        tool: usize,
        layer: usize,
        baseline: u8,
    ) {
        let config = cooling
            .bridge_fan
            .get(tool)
            .unwrap_or(&cooling.bridge_fan[0]);
        let ramp = cooling.ramp(tool);
        // CoolingBuffer.cpp:760–875 recomputes controls and speeds, not requests.
        if let Some(overhang) = ramp.role_speed_for_layer(layer, config.overhang) {
            let fixed = config.internal_bridge.role_speed(None);
            let overhang_enabled = overhang > baseline;
            self.enabled = [overhang_enabled, fixed.is_some() || overhang_enabled];
            self.speeds = [overhang, fixed.unwrap_or(overhang)];
        } else {
            self.enabled = [false; 2];
            self.speeds = [ramp.initial_layer_override(layer).unwrap_or(0); 2];
        }
    }

    pub(super) fn update(&mut self, marker: &str) -> Option<bool> {
        let (role, start) = match marker {
            ";__ARES_ROLE_FAN_OVERHANG_START__\n" => (0, true),
            ";__ARES_ROLE_FAN_OVERHANG_END__\n" => (0, false),
            ";__ARES_ROLE_FAN_BRIDGE_START__\n" => (1, true),
            ";__ARES_ROLE_FAN_BRIDGE_END__\n" => (1, false),
            _ => return None,
        };
        // CoolingBuffer.cpp:925–944: END rechecks output even when the
        // current tool cannot clear a request started by an earlier tool.
        let emit = !start || (self.enabled[role] && !self.active[role]);
        if self.enabled[role] {
            self.active[role] = start;
        }
        Some(emit)
    }

    pub(super) fn speed(&self) -> Option<u8> {
        self.active
            .iter()
            .zip(self.speeds)
            .find_map(|(&active, speed)| active.then_some(speed))
    }
}
