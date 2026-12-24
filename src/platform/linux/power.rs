//! Límite del procesador. El proceso con privilegios guarda y restaura los valores originales.
use super::helper::request;

/// Límite pedido, en porcentaje de la frecuencia sin boost. `None` son los valores originales.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ProcessorPlan {
    limit: Option<u32>,
}

impl ProcessorPlan {
    pub(crate) fn read_active() -> Result<Self, String> {
        Ok(Self::parse(&request("cpu")?))
    }

    fn parse(state: &str) -> Self {
        Self {
            // `changed` queda como 0: nunca coincide con un límite pedido y se vuelve a aplicar.
            limit: (state != "off").then(|| state.parse().unwrap_or(0)),
        }
    }

    pub(crate) fn apply(&self) -> Result<(), String> {
        match self.limit {
            None => request("cpu off"),
            Some(percent) => request(&format!("cpu {percent}")),
        }
        .map(drop)
    }

    pub(crate) fn limited(&self, max_state: u32) -> Self {
        Self {
            limit: Some(max_state),
        }
    }
}

// En Linux el proceso con privilegios restaura el procesador si la app se cierra de golpe, y un
// reinicio también vuelve a los valores originales: no hace falta una copia en disco.
pub(crate) fn save_recovery(_: &ProcessorPlan) -> Result<(), String> {
    Ok(())
}

pub(crate) fn clear_recovery() {}

pub(crate) fn restore_pending_plan() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limit_changed_by_another_program_is_applied_again() {
        let original = ProcessorPlan::parse("off");
        assert_eq!(ProcessorPlan::parse("85"), original.limited(85));
        assert_ne!(ProcessorPlan::parse("changed"), original.limited(85));
        assert_ne!(ProcessorPlan::parse("changed"), original);
    }
}
