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
    /// Voltar ao NexoPlay (botão Guide/Home, ou Select+Start).
    Home,
    /// Abrir o painel de filtros (botão Y / Triangle).
    Filters,
    /// Rolar listas longas para cima (LT / analógico direito).
    ScrollUp,
    /// Rolar listas longas para baixo (RT / analógico direito).
    ScrollDown,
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
            NavAction::Home => "home",
            NavAction::Filters => "filters",
            NavAction::ScrollUp => "scroll-up",
            NavAction::ScrollDown => "scroll-down",
        }
    }

    fn is_repeatable(self) -> bool {
        matches!(
            self,
            NavAction::Left
                | NavAction::Right
                | NavAction::Up
                | NavAction::Down
                | NavAction::ScrollUp
                | NavAction::ScrollDown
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
    /// Y / Triangle: abre o painel de filtros.
    North,
    /// LB / L1.
    LeftBumper,
    /// RB / R1.
    RightBumper,
    /// LT / L2 (gatilho analógico; reserva do LB).
    LeftTrigger,
    /// RT / R2 (gatilho analógico; reserva do RB).
    RightTrigger,
    /// Guide / Home / botão Xbox: volta ao NexoPlay.
    Guide,
    /// Select / Back / View: sozinho não faz nada; com o Start
    /// junto é a reserva do Guide.
    Select,
    /// Start / Menu: sozinho não faz nada; com o Select junto é
    /// a reserva do Guide.
    Start,
}

impl PadButton {
    /// Ação pontual do botão, se houver. Select e Start sozinhos
    /// não têm ação: só a combinação dos dois (reserva do Guide).
    pub fn action(self) -> Option<NavAction> {
        match self {
            PadButton::DPadLeft => Some(NavAction::Left),
            PadButton::DPadRight => Some(NavAction::Right),
            PadButton::DPadUp => Some(NavAction::Up),
            PadButton::DPadDown => Some(NavAction::Down),
            PadButton::South => Some(NavAction::Confirm),
            PadButton::East => Some(NavAction::Back),
            PadButton::North => Some(NavAction::Filters),
            PadButton::LeftBumper => Some(NavAction::PrevSection),
            PadButton::RightBumper => Some(NavAction::NextSection),
            PadButton::LeftTrigger => Some(NavAction::ScrollUp),
            PadButton::RightTrigger => Some(NavAction::ScrollDown),
            PadButton::Guide => Some(NavAction::Home),
            PadButton::Select | PadButton::Start => None,
        }
    }
}

/// Eixos dos analógicos (esquerdo navega, direito rola listas).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadAxis {
    LeftStickX,
    LeftStickY,
    RightStickY,
}

/// Zona morta do analógico: abaixo disso é ruído/drift.
pub const DEADZONE: f32 = 0.55;
/// Espera antes de começar a repetir com a direção segurada.
pub const REPEAT_DELAY_MS: u64 = 400;
/// Intervalo entre repetições com a direção segurada.
pub const REPEAT_INTERVAL_MS: u64 = 140;

/// Intervalo da revarredura de gamepads quando nenhum está
/// conectado. O gamepad virtual do Moonlight/Sunshine pode ser
/// criado depois que o NexoPlay abriu, e o hotplug nem sempre
/// avisa (udev/inotify): sem revarrer, o controle só aparece
/// reiniciando a sessão, que era o defeito relatado.
pub const RESCAN_INTERVAL_MS: u64 = 3_000;

/// Presença de controle: decide quando revarrer os dispositivos
/// e quando avisar a interface que o estado mudou (para o
/// indicador "Controle não detectado"). Tempos injetados.
#[derive(Debug, Default)]
pub struct PadPresence {
    connected: Option<bool>,
    last_scan_ms: Option<u64>,
}

impl PadPresence {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registra quantos controles a leitura enxerga agora.
    /// Devolve `Some(conectado)` só quando o estado muda
    /// (incluindo a primeira observação), para a interface
    /// mostrar/esconder o indicador sem repetir aviso.
    pub fn observe(&mut self, count: usize) -> Option<bool> {
        let connected = count > 0;
        if self.connected == Some(connected) {
            return None;
        }
        self.connected = Some(connected);
        Some(connected)
    }

    pub fn is_connected(&self) -> bool {
        self.connected == Some(true)
    }

    /// Deve revarrer os dispositivos agora? Só quando nenhum
    /// controle está conectado (revarrer com controle em uso
    /// poderia derrubar eventos) e o intervalo já passou.
    /// A primeira revarredura espera o intervalo a partir da
    /// abertura, para não brigar com a leitura inicial.
    pub fn should_rescan(&mut self, now_ms: u64) -> bool {
        if self.is_connected() {
            return false;
        }
        match self.last_scan_ms {
            None => {
                self.last_scan_ms = Some(now_ms);
                false
            }
            Some(last) if now_ms.saturating_sub(last) >= RESCAN_INTERVAL_MS => {
                self.last_scan_ms = Some(now_ms);
                true
            }
            Some(_) => false,
        }
    }

    /// Evento de conexão/desconexão chegou: a próxima
    /// observação decide o indicador, e se ficar sem controle
    /// a revarredura volta a contar do zero.
    pub fn note_hotplug_event(&mut self, now_ms: u64) {
        self.last_scan_ms = Some(now_ms);
    }
}

/// Estado do controle: quais direções estão seguradas e quando
/// cada uma deve repetir. Tempos em milissegundos monotônicos,
/// injetados por quem chama (testável sem relógio real).
#[derive(Debug, Default)]
pub struct PadMapper {
    /// Direção segurada -> próximo instante de repetição.
    held: BTreeMap<NavAction, u64>,
    /// Direção atual de cada eixo, para detectar saída da zona morta.
    axis_dir: BTreeMap<&'static str, Option<NavAction>>,
    select_down: bool,
    start_down: bool,
    /// Combinação Select+Start já disparou; só redispara depois
    /// de soltar os dois (segurar não repete o Home).
    home_combo_fired: bool,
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
        match button {
            PadButton::Select => self.select_down = true,
            PadButton::Start => self.start_down = true,
            _ => {}
        }
        // Reserva do Guide: Select+Start juntos voltam ao
        // NexoPlay, uma vez só, sem trocar de seção junto
        // (nenhum dos dois tem ação própria).
        if self.select_down && self.start_down && !self.home_combo_fired {
            self.home_combo_fired = true;
            return vec![NavAction::Home];
        }
        match button.action() {
            Some(action) if action.is_repeatable() => {
                self.press_direction(action, now_ms)
            }
            Some(action) => vec![action],
            None => Vec::new(),
        }
    }

    pub fn button_released(&mut self, button: PadButton) {
        match button {
            PadButton::Select => self.select_down = false,
            PadButton::Start => self.start_down = false,
            _ => {}
        }
        if !self.select_down && !self.start_down {
            self.home_combo_fired = false;
        }
        if let Some(action) = button.action() {
            if action.is_repeatable() {
                self.release_direction(action);
            }
        }
    }

    /// Eixo do analógico com zona morta: cruzar o limiar
    /// aperta a direção/rolagem, voltar para dentro solta.
    pub fn axis_changed(&mut self, axis: PadAxis, value: f32, now_ms: u64) -> Vec<NavAction> {
        let (key, negative, positive) = match axis {
            PadAxis::LeftStickX => ("x", NavAction::Left, NavAction::Right),
            PadAxis::LeftStickY => ("y", NavAction::Up, NavAction::Down),
            PadAxis::RightStickY => ("ry", NavAction::ScrollUp, NavAction::ScrollDown),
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
        self.select_down = false;
        self.start_down = false;
        self.home_combo_fired = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn botoes_mapeiam_para_acoes() {
        assert_eq!(PadButton::South.action(), Some(NavAction::Confirm));
        assert_eq!(PadButton::East.action(), Some(NavAction::Back));
        assert_eq!(PadButton::LeftBumper.action(), Some(NavAction::PrevSection));
        assert_eq!(PadButton::RightBumper.action(), Some(NavAction::NextSection));
        // Gatilhos (LT/RT) rolam listas longas.
        assert_eq!(PadButton::LeftTrigger.action(), Some(NavAction::ScrollUp));
        assert_eq!(PadButton::RightTrigger.action(), Some(NavAction::ScrollDown));
        let mut pad = PadMapper::new();
        assert_eq!(
            pad.button_pressed(PadButton::RightTrigger, 0),
            vec![NavAction::ScrollDown]
        );
        assert_eq!(NavAction::PrevSection.as_str(), "prev-section");
        assert_eq!(NavAction::ScrollDown.as_str(), "scroll-down");
    }

    #[test]
    fn analogico_direito_e_gatilhos_rolam_e_repetem() {
        let mut pad = PadMapper::new();
        assert_eq!(
            pad.axis_changed(PadAxis::RightStickY, 0.85, 0),
            vec![NavAction::ScrollDown]
        );
        assert_eq!(pad.tick(REPEAT_DELAY_MS), vec![NavAction::ScrollDown]);
        assert!(pad.axis_changed(PadAxis::RightStickY, 0.0, 500).is_empty());
        assert!(pad.tick(10_000).is_empty());

        assert_eq!(
            pad.button_pressed(PadButton::LeftTrigger, 1000),
            vec![NavAction::ScrollUp]
        );
        assert_eq!(
            pad.tick(1000 + REPEAT_DELAY_MS),
            vec![NavAction::ScrollUp]
        );
        pad.button_released(PadButton::LeftTrigger);
        assert!(pad.tick(10_000).is_empty());
    }

    #[test]
    fn y_abre_filtros_sem_conflito() {
        let mut pad = PadMapper::new();
        assert_eq!(pad.button_pressed(PadButton::North, 0), vec![NavAction::Filters]);
        assert_eq!(NavAction::Filters.as_str(), "filters");
        assert!(pad.tick(10_000).is_empty());
        // A/B/LB/RB/Guide continuam nos lugares deles.
        assert_eq!(pad.button_pressed(PadButton::South, 10), vec![NavAction::Confirm]);
        assert_eq!(pad.button_pressed(PadButton::East, 20), vec![NavAction::Back]);
        assert_eq!(pad.button_pressed(PadButton::RightBumper, 30), vec![NavAction::NextSection]);
        assert_eq!(pad.button_pressed(PadButton::Guide, 40), vec![NavAction::Home]);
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
    fn guide_volta_ao_nexoplay() {
        let mut pad = PadMapper::new();
        assert_eq!(pad.button_pressed(PadButton::Guide, 0), vec![NavAction::Home]);
        assert_eq!(NavAction::Home.as_str(), "home");
        // Pontual: segurar o Guide não repete.
        assert!(pad.tick(10_000).is_empty());
    }

    #[test]
    fn select_start_juntos_sao_reserva_do_guide() {
        let mut pad = PadMapper::new();
        // Sozinhos, nenhum dos dois faz nada (nem troca de seção).
        assert!(pad.button_pressed(PadButton::Select, 0).is_empty());
        assert!(pad.tick(10_000).is_empty());
        // Juntos: Home, uma vez só.
        assert_eq!(pad.button_pressed(PadButton::Start, 10), vec![NavAction::Home]);
        assert!(pad.button_pressed(PadButton::Start, 20).is_empty());
        assert!(pad.tick(20_000).is_empty());
        // Soltar um e apertar de novo com o outro segurado não
        // redispara; soltar os dois rearma a combinação.
        pad.button_released(PadButton::Start);
        assert!(pad.button_pressed(PadButton::Start, 30).is_empty());
        pad.button_released(PadButton::Start);
        pad.button_released(PadButton::Select);
        assert!(pad.button_pressed(PadButton::Start, 40).is_empty());
        assert_eq!(pad.button_pressed(PadButton::Select, 50), vec![NavAction::Home]);
        // LB/RB continuam trocando de seção, sem conflito.
        assert_eq!(
            pad.button_pressed(PadButton::LeftBumper, 60),
            vec![NavAction::PrevSection]
        );
        assert_eq!(
            pad.button_pressed(PadButton::RightBumper, 70),
            vec![NavAction::NextSection]
        );
    }

    #[test]
    fn presenca_avisa_so_quando_muda() {
        let mut presence = PadPresence::new();
        // Primeira observação já avisa: interface mostra o
        // indicador se abriu sem controle.
        assert_eq!(presence.observe(0), Some(false));
        assert_eq!(presence.observe(0), None);
        // Controle virtual criado depois da abertura: some o
        // indicador, uma vez só.
        assert_eq!(presence.observe(1), Some(true));
        assert_eq!(presence.observe(2), None);
        assert!(presence.is_connected());
        assert_eq!(presence.observe(0), Some(false));
    }

    #[test]
    fn revarredura_so_sem_controle_e_no_intervalo() {
        let mut presence = PadPresence::new();
        presence.observe(0);
        // Abertura: espera o intervalo antes da primeira.
        assert!(!presence.should_rescan(0));
        assert!(!presence.should_rescan(RESCAN_INTERVAL_MS - 1));
        assert!(presence.should_rescan(RESCAN_INTERVAL_MS));
        // Não repete antes do próximo intervalo.
        assert!(!presence.should_rescan(RESCAN_INTERVAL_MS + 100));
        assert!(presence.should_rescan(2 * RESCAN_INTERVAL_MS));
        // Com controle conectado, nunca revarre (não derruba
        // LB/RB/Guide em uso).
        presence.observe(1);
        assert!(!presence.should_rescan(100 * RESCAN_INTERVAL_MS));
        // Desconectou: volta a revarrer no intervalo.
        presence.observe(0);
        presence.note_hotplug_event(100 * RESCAN_INTERVAL_MS);
        assert!(!presence.should_rescan(100 * RESCAN_INTERVAL_MS + 1));
        assert!(presence.should_rescan(101 * RESCAN_INTERVAL_MS));
    }

    #[test]
    fn reset_solta_tudo() {
        let mut pad = PadMapper::new();
        pad.button_pressed(PadButton::DPadDown, 0);
        pad.reset();
        assert!(pad.tick(10_000).is_empty());
    }
}
