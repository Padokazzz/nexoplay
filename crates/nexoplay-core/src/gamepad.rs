//! Mapeamento puro de controle para ações de navegação.
//!
//! A casca Tauri lê o gamepad nativamente (gilrs) e traduz os
//! eventos para os tipos daqui; a interface só recebe a ação pronta.
//! Sem dependência de hardware, dá para testar botão, eixo, zona
//! morta e repetição ao segurar em qualquer sistema.

use std::collections::BTreeMap;

/// Ação de navegação enviada à interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NavAction {
    Left,
    Right,
    Up,
    Down,
    Confirm,
    Back,
    PrevSection,
    NextSection,
}

impl NavAction {
    pub fn as_str(self) -> &'static str {
        match self {
            NavAction::Left => "left",
            NavAction::Right => "right",
            NavAction::Up => "up",
            NavAction::Down => "down",
            NavAction::Confirm => "confirm",
            NavAction::Back => "back",
            NavAction::PrevSection => "prev-section",
            NavAction::NextSection => "next-section",
        }
    }

    fn is_direction(self) -> bool {
        matches!(
            self,
            NavAction::Left | NavAction::Right | NavAction::Up | NavAction::Down
        )
    }
}

/// Botões que interessam à navegação (nomes no padrão Xbox).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadButton {
    DPadLeft,
    DPadRight,
    DPadUp,
    DPadDown,
    /// A / Cross.
    South,
    /// B / Circle.
    East,
    /// LB / L1.
    LeftBumper,
    /// RB / R1.
    RightBumper,
    /// LT / L2 (gatilho analógico; reserva do LB).
    LeftTrigger,
    /// RT / R2 (gatilho analógico; reserva do RB).
    RightTrigger,
}

impl PadButton {
    pub fn action(self) -> NavAction {
        match self {
            PadButton::DPadLeft => NavAction::Left,
            PadButton::DPadRight => NavAction::Right,
            PadButton::DPadUp => NavAction::Up,
            PadButton::DPadDown => NavAction::Down,
            PadButton::South => NavAction::Confirm,
            PadButton::East => NavAction::Back,
            PadButton::LeftBumper | PadButton::LeftTrigger => NavAction::PrevSection,
            PadButton::RightBumper | PadButton::RightTrigger => NavAction::NextSection,
        }
    }
}

/// Eixos do analógico esquerdo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadAxis {
    LeftStickX,
    LeftStickY,
}

/// Zona morta do analógico: abaixo disso é ruído/drift.
pub const DEADZONE: f32 = 0.55;
/// Espera antes de começar a repetir com a direção segurada.
pub const REPEAT_DELAY_MS: u64 = 400;
/// Intervalo entre repetições com a direção segurada.
pub const REPEAT_INTERVAL_MS: u64 = 140;

/// Estado do controle: quais direções estão seguradas e quando
/// cada uma deve repetir. Tempos em milissegundos monotônicos,
/// injetados por quem chama (testável sem relógio real).
#[derive(Debug, Default)]
pub struct PadMapper {
    /// Direção segurada -> próximo instante de repetição.
    held: BTreeMap<NavAction, u64>,
    /// Direção atual de cada eixo, para detectar saída da zona morta.
    axis_dir: BTreeMap<&'static str, Option<NavAction>>,
}

impl PadMapper {
    pub fn new() -> Self {
        Self::default()
    }

    fn press_direction(&mut self, action: NavAction, now_ms: u64) -> Vec<NavAction> {
        if self.held.contains_key(&action) {
            return Vec::new();
        }
        self.held.insert(action, now_ms + REPEAT_DELAY_MS);
        vec![action]
    }

    fn release_direction(&mut self, action: NavAction) {
        self.held.remove(&action);
    }

    /// Botão apertado: direção entra no estado segurado (repete),
    /// ação pontual (A/B/LB/RB) dispara uma vez.
    pub fn button_pressed(&mut self, button: PadButton, now_ms: u64) -> Vec<NavAction> {
        let action = button.action();
        if action.is_direction() {
            self.press_direction(action, now_ms)
        } else {
            vec![action]
        }
    }

    pub fn button_released(&mut self, button: PadButton) {
        let action = button.action();
        if action.is_direction() {
            self.release_direction(action);
        }
    }

    /// Eixo do analógico esquerdo com zona morta: cruzar o limiar
    /// aperta a direção, voltar para dentro solta.
    pub fn axis_changed(&mut self, axis: PadAxis, value: f32, now_ms: u64) -> Vec<NavAction> {
        let (key, negative, positive) = match axis {
            PadAxis::LeftStickX => ("x", NavAction::Left, NavAction::Right),
            PadAxis::LeftStickY => ("y", NavAction::Up, NavAction::Down),
        };
        let direction = if value <= -DEADZONE {
            Some(negative)
        } else if value >= DEADZONE {
            Some(positive)
        } else {
            None
        };
        let previous = self.axis_dir.get(key).copied().flatten();
        if previous == direction {
            return Vec::new();
        }
        if let Some(old) = previous {
            self.release_direction(old);
        }
        self.axis_dir.insert(key, direction);
        match direction {
            Some(action) => self.press_direction(action, now_ms),
            None => Vec::new(),
        }
    }

    /// Repetições vencidas das direções seguradas.
    pub fn tick(&mut self, now_ms: u64) -> Vec<NavAction> {
        let mut actions = Vec::new();
        for (action, next_repeat) in self.held.iter_mut() {
            if now_ms >= *next_repeat {
                actions.push(*action);
                *next_repeat = now_ms + REPEAT_INTERVAL_MS;
            }
        }
        actions
    }

    /// Controle desconectado: nada fica segurado.
    pub fn reset(&mut self) {
        self.held.clear();
        self.axis_dir.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn botoes_mapeiam_para_acoes() {
        assert_eq!(PadButton::South.action(), NavAction::Confirm);
        assert_eq!(PadButton::East.action(), NavAction::Back);
        assert_eq!(PadButton::LeftBumper.action(), NavAction::PrevSection);
        assert_eq!(PadButton::RightBumper.action(), NavAction::NextSection);
        // Gatilhos como reserva: alguns controles virtuais
        // (Moonlight/Sunshine) entregam LB/RB como gatilho.
        assert_eq!(PadButton::LeftTrigger.action(), NavAction::PrevSection);
        assert_eq!(PadButton::RightTrigger.action(), NavAction::NextSection);
        let mut pad = PadMapper::new();
        assert_eq!(
            pad.button_pressed(PadButton::RightTrigger, 0),
            vec![NavAction::NextSection]
        );
        assert_eq!(NavAction::PrevSection.as_str(), "prev-section");
    }

    #[test]
    fn acao_pontual_nao_repete() {
        let mut pad = PadMapper::new();
        assert_eq!(pad.button_pressed(PadButton::South, 0), vec![NavAction::Confirm]);
        assert!(pad.tick(10_000).is_empty());
    }

    #[test]
    fn direcional_repete_ao_segurar_e_para_ao_soltar() {
        let mut pad = PadMapper::new();
        assert_eq!(pad.button_pressed(PadButton::DPadRight, 0), vec![NavAction::Right]);
        // Apertar de novo sem soltar não duplica.
        assert!(pad.button_pressed(PadButton::DPadRight, 50).is_empty());
        assert!(pad.tick(REPEAT_DELAY_MS - 1).is_empty());
        assert_eq!(pad.tick(REPEAT_DELAY_MS), vec![NavAction::Right]);
        assert_eq!(
            pad.tick(REPEAT_DELAY_MS + REPEAT_INTERVAL_MS),
            vec![NavAction::Right]
        );
        pad.button_released(PadButton::DPadRight);
        assert!(pad.tick(10_000).is_empty());
    }

    #[test]
    fn analogico_respeita_zona_morta() {
        let mut pad = PadMapper::new();
        assert!(pad.axis_changed(PadAxis::LeftStickX, 0.3, 0).is_empty());
        assert!(pad.axis_changed(PadAxis::LeftStickX, -0.54, 10).is_empty());
        assert_eq!(
            pad.axis_changed(PadAxis::LeftStickX, -0.9, 20),
            vec![NavAction::Left]
        );
        // Continuar segurado não redispara; voltar ao centro solta.
        assert!(pad.axis_changed(PadAxis::LeftStickX, -1.0, 30).is_empty());
        assert!(pad.axis_changed(PadAxis::LeftStickX, 0.0, 40).is_empty());
        assert!(pad.tick(10_000).is_empty());
        // Eixo Y: para cima é negativo.
        assert_eq!(
            pad.axis_changed(PadAxis::LeftStickY, -0.8, 50),
            vec![NavAction::Up]
        );
        assert_eq!(
            pad.axis_changed(PadAxis::LeftStickY, 0.8, 60),
            vec![NavAction::Down]
        );
    }

    #[test]
    fn reset_solta_tudo() {
        let mut pad = PadMapper::new();
        pad.button_pressed(PadButton::DPadDown, 0);
        pad.reset();
        assert!(pad.tick(10_000).is_empty());
    }
}
