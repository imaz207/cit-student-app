// Minimal, XSS-safe Markdown renderer for assistant answers.
//
// All text is HTML-escaped before any formatting is applied. Links are rendered
// as non-navigable spans (the webview must never leave the app), and fenced
// code blocks / inline code are protected from further formatting.

function escapeHtml(s: string): string {
  return s
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

function splitTableRow(line: string): string[] {
  let t = line.trim();
  if (t.startsWith('|')) t = t.slice(1);
  if (t.endsWith('|')) t = t.slice(0, -1);
  return t.split('|').map((c) => c.trim());
}

function isTableSeparator(line: string): boolean {
  if (!line.includes('|') || !line.includes('-')) return false;
  const cells = splitTableRow(line);
  return cells.length > 0 && cells.every((c) => /^:?-{1,}:?$/.test(c));
}

function isBlockStart(line: string): boolean {
  const t = line.trim();
  return (
    /^#{1,4}\s/.test(t) ||
    /^>\s?/.test(t) ||
    /^[-*•]\s+/.test(t) ||
    /^\d+[.)]\s+/.test(t) ||
    /^([-*_])\1{2,}$/.test(t.replace(/\s/g, '')) ||
    /^\u0000B\d+\u0000$/.test(t)
  );
}

function renderInline(raw: string, stash: (html: string) => string): string {
  let s = escapeHtml(raw);

  // Inline code first (its content must stay literal).
  s = s.replace(/`([^`\n]+)`/g, (_m, code: string) => stash(`<code class="md-code">${code}</code>`));

  // Links: display only, never navigable inside the app.
  s = s.replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (_m, label: string, url: string) => {
    if (/^https?:\/\//i.test(url)) {
      return `<span class="md-link" title="${url}" dir="ltr">${label}</span>`;
    }
    return label;
  });

  // Emphasis.
  s = s.replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
  s = s.replace(/__([^_]+)__/g, '<strong>$1</strong>');
  s = s.replace(/~~([^~]+)~~/g, '<del>$1</del>');
  s = s.replace(/(^|[^*])\*([^*\n]+)\*/g, '$1<em>$2</em>');
  return s;
}

export function renderMarkdown(source: string): string {
  if (!source) return '';
  const blocks: string[] = [];
  const stash = (html: string): string => {
    const key = `\u0000B${blocks.length}\u0000`;
    blocks.push(html);
    return key;
  };

  let text = source.replace(/\r\n?/g, '\n');

  // Fenced code blocks.
  text = text.replace(/```([^\n`]*)\n([\s\S]*?)```/g, (_m, lang: string, code: string) => {
    const cleanLang = lang.trim();
    const cls = /^[a-zA-Z0-9_+#.-]{1,24}$/.test(cleanLang)
      ? ` class="lang-${escapeHtml(cleanLang)}"`
      : '';
    return `\n${stash(`<pre class="md-pre"><code${cls}>${escapeHtml(code.replace(/\n$/, ''))}</code></pre>`)}\n`;
  });

  const lines = text.split('\n');
  let html = '';
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];
    const trimmed = line.trim();
    if (trimmed === '') {
      i++;
      continue;
    }

    // Stashed block (code) alone on its own line.
    if (/^\u0000B\d+\u0000$/.test(trimmed)) {
      html += trimmed;
      i++;
      continue;
    }

    // Heading.
    const heading = /^(#{1,4})\s+(.*)$/.exec(trimmed);
    if (heading) {
      const level = Math.min(heading[1].length + 1, 5);
      html += `<h${level} class="md-h">${renderInline(heading[2], stash)}</h${level}>`;
      i++;
      continue;
    }

    // Horizontal rule.
    if (/^([-*_])\1{2,}$/.test(trimmed.replace(/\s/g, ''))) {
      html += '<hr class="md-hr"/>';
      i++;
      continue;
    }

    // Blockquote (single-level, inline formatting).
    if (/^>\s?/.test(trimmed)) {
      const buf: string[] = [];
      while (i < lines.length && /^>\s?/.test(lines[i].trim())) {
        buf.push(lines[i].trim().replace(/^>\s?/, ''));
        i++;
      }
      html += `<blockquote class="md-quote">${buf.map((l) => renderInline(l, stash)).join('<br/>')}</blockquote>`;
      continue;
    }

    // Table.
    if (line.includes('|') && i + 1 < lines.length && isTableSeparator(lines[i + 1])) {
      const header = splitTableRow(line);
      i += 2;
      const rows: string[][] = [];
      while (i < lines.length && lines[i].includes('|') && lines[i].trim() !== '') {
        rows.push(splitTableRow(lines[i]));
        i++;
      }
      let table =
        '<div class="md-table-wrap"><table class="md-table"><thead><tr>' +
        header.map((c) => `<th>${renderInline(c, stash)}</th>`).join('') +
        '</tr></thead><tbody>';
      for (const row of rows) {
        table +=
          '<tr>' +
          header.map((_, idx) => `<td>${renderInline(row[idx] ?? '', stash)}</td>`).join('') +
          '</tr>';
      }
      table += '</tbody></table></div>';
      html += table;
      continue;
    }

    // Unordered list.
    if (/^[-*•]\s+/.test(trimmed)) {
      let list = '<ul class="md-list">';
      while (i < lines.length && /^\s*[-*•]\s+/.test(lines[i])) {
        list += `<li>${renderInline(lines[i].replace(/^\s*[-*•]\s+/, ''), stash)}</li>`;
        i++;
      }
      list += '</ul>';
      html += list;
      continue;
    }

    // Ordered list.
    if (/^\d+[.)]\s+/.test(trimmed)) {
      let list = '<ol class="md-list md-ol">';
      while (i < lines.length && /^\s*\d+[.)]\s+/.test(lines[i])) {
        list += `<li>${renderInline(lines[i].replace(/^\s*\d+[.)]\s+/, ''), stash)}</li>`;
        i++;
      }
      list += '</ol>';
      html += list;
      continue;
    }

    // Paragraph.
    const buf: string[] = [];
    while (i < lines.length) {
      const cur = lines[i];
      if (cur.trim() === '') break;
      if (buf.length > 0 && isBlockStart(cur)) break;
      buf.push(cur);
      i++;
    }
    html += `<p class="md-p">${buf.map((l) => renderInline(l.trim(), stash)).join('<br/>')}</p>`;
  }

  return html.replace(/\u0000B(\d+)\u0000/g, (_m, idx: string) => blocks[Number(idx)] ?? '');
}
