export interface CardWords {
  kind: 'drive' | 'backup' | 'folder';
  name: string;
  recoveryCode: string;
  setupKey: string | null;
  /** When it was made, in seconds since 1970. */
  made: number;
}

/** The recovery card as a plain text file. */
export function cardText({ kind, name, recoveryCode, setupKey, made }: CardWords): string {
  const lines = [
    'HUTER HOME RECOVERY CARD',
    '',
    `${{ drive: 'Drive', backup: 'Backup', folder: 'Folder' }[kind]}: ${name}`,
    `Made: ${new Date(made * 1000).toISOString().slice(0, 10)}`,
    '',
    'Recovery code',
    `  ${recoveryCode}`,
    `  Opens the ${kind} on its own if you lose the password, key file or phone.`,
    '',
  ];
  if (setupKey) {
    lines.push(
      'Setup key',
      `  ${setupKey}`,
      `  Needed the first time you open the ${kind} on another PC, or for a new phone.`,
      '',
    );
  }
  lines.push(`Print this and keep it at home, away from the ${kind}. Then delete the file.`, '');
  return lines.join('\r\n');
}
