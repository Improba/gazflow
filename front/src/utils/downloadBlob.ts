import { Notify } from 'quasar';
import { desktop, isDesktop } from 'src/services/desktop';

export function downloadBlob(blob: Blob, filename: string): void {
  if (isDesktop) {
    desktop.saveFile(blob, filename).then(
      saved => { if (saved) Notify.create({ message: `${filename} enregistré`, color: 'positive', icon: 'check' }); },
      failure => { Notify.create({ message: `Enregistrement impossible. ${failure}`, color: 'negative', icon: 'error' }); },
    );
    return;
  }
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url;
  link.download = filename;
  link.click();
  URL.revokeObjectURL(url);
}

export function downloadCalculation(networkHash: string, calculation: { kind: string; request: object }) {
  const input = { schema_version: 'gazflow-calculation/v1', network_sha256: networkHash, ...calculation };
  const blob = new Blob([JSON.stringify(input, null, 2)], { type: 'application/json' });
  if (blob.size > 2 * 1024 * 1024) throw new Error('Le fichier dépasse la limite de 2 Mio du moteur hors ligne.');
  downloadBlob(blob, 'calcul.json');
}
