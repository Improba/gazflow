import type { PipeDto } from 'src/stores/network';
import { equipmentKindLabel, isEquipmentKind } from 'src/utils/equipmentLabels';
import { escapeHtml } from 'src/utils/escapeHtml';

/** Fiche HTML d'une conduite ou d'un organe, affichée au clic sur la carte. */
export function buildPipeDescription(pipe: PipeDto): string {
  const kindLine = isEquipmentKind(pipe.kind)
    ? `<p>Type : <b>${escapeHtml(equipmentKindLabel(pipe.kind))}</b></p>`
    : '';
  const eq = pipe.equipment;
  const eqLines: string[] = [];
  if (eq?.regulator_setpoint_bar != null) {
    eqLines.push(`Consigne : ${eq.regulator_setpoint_bar} bar`);
  }
  if (eq?.delivery_min_pressure_bar != null) {
    eqLines.push(`P min contractuel : ${eq.delivery_min_pressure_bar} bar`);
  }
  if (eq?.control_valve_cv != null) {
    eqLines.push(`Cv : ${eq.control_valve_cv}`);
  }
  if (eq?.control_valve_opening_pct != null) {
    eqLines.push(`Ouverture : ${eq.control_valve_opening_pct} %`);
  }
  const eqHtml =
    eqLines.length > 0
      ? `<p>${eqLines.map((l) => escapeHtml(l)).join('<br/>')}</p>`
      : '';
  return `<p>Conduite <b>${escapeHtml(pipe.id)}</b></p>
          <p>${escapeHtml(pipe.from)} → ${escapeHtml(pipe.to)}</p>
          <p>L : ${pipe.length_km} km | D : ${pipe.diameter_mm} mm</p>
          ${kindLine}${eqHtml}`;
}
