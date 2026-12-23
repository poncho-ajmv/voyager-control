pub(crate) const BAR_ROW_INDEX: u16 = 2;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HidControlValue {
    pub(crate) data_index: u16,
    pub(crate) raw_value: u32,
}

pub(crate) fn bar_press_positions(values: &[HidControlValue]) -> (bool, Vec<u16>) {
    let mut second_row = false;
    let mut positions = Vec::new();
    for value in values {
        if value.raw_value == 0 {
            continue;
        }
        match value.data_index {
            BAR_ROW_INDEX => second_row = true,
            3..=8 => positions.push(value.data_index),
            _ => {}
        }
    }
    positions.sort_unstable();
    positions.dedup();
    (second_row, positions)
}

pub(crate) fn bar_key_for_position(second_row: bool, position: u16) -> Option<usize> {
    match (second_row, position) {
        (false, 3..=7) => Some((position - 3) as usize),
        (true, 4..=8) => Some((position + 1) as usize),
        _ => None,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum BarInput {
    Key(usize),
    PreviousPage,
    NextPage,
}

pub(crate) fn decode_bar_press(
    previous: Option<&[HidControlValue]>,
    active: &[HidControlValue],
) -> Option<BarInput> {
    let previous = previous?;
    let (second_row, positions) = bar_press_positions(active);
    let (_, previous_positions) = bar_press_positions(previous);
    let mut rising = positions
        .into_iter()
        .filter(|position| !previous_positions.contains(position));
    let position = rising.next()?;
    if rising.next().is_some() {
        return None;
    }
    match (second_row, position) {
        (false, 8) => Some(BarInput::PreviousPage),
        (true, 3) => Some(BarInput::NextPage),
        _ => bar_key_for_position(second_row, position).map(BarInput::Key),
    }
}

pub(crate) fn encode_hid_data_signal(report_id: u8, data_index: u16, raw_value: u32) -> [u8; 8] {
    let data_index = data_index.to_le_bytes();
    let raw_value = raw_value.to_le_bytes();
    [
        0xD1,
        report_id,
        data_index[0],
        data_index[1],
        raw_value[0],
        raw_value[1],
        raw_value[2],
        raw_value[3],
    ]
}

pub(crate) enum InputEvent {
    Ready(bool, String),
    Key(usize),
    KeyboardPress(u16, bool),
    Arrow(bool),
}
