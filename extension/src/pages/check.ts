import { readEmailFile } from '../lib/email-file.ts';
import { ask } from '../lib/messages.ts';
import { checkMessage, type LinkCheck, type Message } from '../lib/scam.ts';
import { t } from '../lib/text.ts';
import { get, make, setUpPage } from './page.ts';

const MAX_FILE_BYTES = 25 * 1024 * 1024;

setUpPage();
document.title = `${t('check_title')} · Hüter Guard`;
const box = get<HTMLTextAreaElement>('message');

const isListed: LinkCheck = async (url) => {
  const [verdict] = await ask('check-links', { urls: [url.href] });
  return verdict?.level === 'danger' ? verdict.kind : null;
};

async function check(message: Message): Promise<void> {
  const { verdict, findings } = await checkMessage(message, isListed);
  get('shape').className = `status ${verdict}`;
  get('verdict').textContent = t(`verdict_${verdict}`);
  get('advice').textContent = t(`verdict_${verdict}_text`);
  get('reasons').replaceChildren(
    ...findings.map(({ reason, detail }) => {
      const item = make('li', '', t(`scam_${reason}`));
      if (detail) item.append(make('q', '', detail));
      return item;
    }),
  );
  showResult();
}

function showResult(): void {
  const result = get('result');
  result.hidden = false;
  result.focus({ preventScroll: true });
  result.scrollIntoView({ block: 'nearest' });
}

async function checkFile(file: File): Promise<void> {
  try {
    if (file.size > MAX_FILE_BYTES) throw new Error('Too large');
    const message = await readEmailFile(await file.arrayBuffer());
    if (!message.text && !message.fromAddress) throw new Error('Not an email');
    box.value = [message.subject, message.text].filter(Boolean).join('\n\n').trim();
    await check(message);
  } catch {
    get('shape').className = 'status nothing';
    get('verdict').textContent = t('check_bad_file');
    get('advice').textContent = t('check_bad_file_text');
    get('reasons').replaceChildren();
    showResult();
  }
}

get<HTMLFormElement>('form').addEventListener('submit', (event) => {
  event.preventDefault();
  if (box.value.trim()) void check({ text: box.value });
  else box.focus();
});

get<HTMLInputElement>('file').addEventListener('change', (event) => {
  const input = event.target as HTMLInputElement;
  const [file] = input.files ?? [];
  if (file) void checkFile(file);
  input.value = '';
});

addEventListener('dragover', (event) => {
  if (!event.dataTransfer?.types.includes('Files')) return;
  event.preventDefault();
  document.body.classList.add('dropping');
});
addEventListener('dragleave', (event) => {
  if (!event.relatedTarget) document.body.classList.remove('dropping');
});
addEventListener('drop', (event) => {
  document.body.classList.remove('dropping');
  const [file] = event.dataTransfer?.files ?? [];
  if (!file) return;
  event.preventDefault();
  void checkFile(file);
});
