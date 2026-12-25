import {
  BookAddress,
  CHARS_PER_LINE,
  LINES_PER_PAGE,
  PAGES_PER_BOOK,
  formatAddressCompact,
  splitPageLines,
} from '../library/constants';
import { scanAccidentalWords } from '../library/wordScanner';
import {
  LifeStory,
  exportLifeStoryAsText,
  verifyLifeStory,
} from '../story/lifeStoryGenerator';

export interface BookReaderCallbacks {
  getPage: (pageIndex: number) => string;
  onPageChanged: (pageIndex: number, accidentalWords: string[]) => void;
  onTakeOrDropSatchel?: () => boolean; // returns new isInSatchel
  onSaveBookmark?: (page: number, label: string, note: string) => void;
  onClose: () => void;
}

export interface BookReaderOptions {
  mode: 'library' | 'life-story-archive';
  title: string;
  address?: BookAddress;
  spineText?: string;
  isInSatchel?: boolean;
  satchelFull?: boolean;
  initialPage?: number; // 0-indexed
  lifeStoryForArchive?: LifeStory;
  callbacks: BookReaderCallbacks;
}

function escapeHtml(text: string): string {
  return text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;');
}

function buildColumnRuler(showLineNumbers: boolean): string {
  const prefix = showLineNumbers ? '    ' : '';
  let ruler = '';
  for (let c = 1; c <= CHARS_PER_LINE; c++) {
    if (c % 10 === 0) {
      const label = String(c);
      ruler = ruler.slice(0, Math.max(0, ruler.length - (label.length - 1))) + label;
    } else if (c % 5 === 0) {
      ruler += '+';
    } else {
      ruler += '·';
    }
  }
  return prefix + ruler;
}

export class BookReaderOverlay {
  private root: HTMLElement;
  private opts: BookReaderOptions;
  private currentPage: number;
  private showRuler = false;
  private highlightWords = true;
  private isInSatchel: boolean;
  private keyHandler: (e: KeyboardEvent) => void;

  constructor(container: HTMLElement, opts: BookReaderOptions) {
    this.opts = opts;
    this.currentPage = Math.max(0, Math.min(PAGES_PER_BOOK - 1, opts.initialPage ?? 0));
    this.isInSatchel = opts.isInSatchel ?? false;
    this.highlightWords = opts.mode === 'library';

    this.root = document.createElement('div');
    this.root.className = 'modal-backdrop';
    container.appendChild(this.root);

    const openedAt = performance.now();
    this.keyHandler = (e: KeyboardEvent) => {
      if (performance.now() - openedAt < 80) return;
      if (document.activeElement?.tagName === 'INPUT' || document.activeElement?.tagName === 'TEXTAREA') {
        if (e.key === 'Escape') {
          (document.activeElement as HTMLElement).blur();
        }
        return;
      }
      if (e.key === 'Escape' || e.key === 'e' || e.key === 'E') {
        e.preventDefault();
        this.close();
      } else if (e.key === 'ArrowRight' || e.key === 'd' || e.key === 'D') {
        e.preventDefault();
        this.goToPage(this.currentPage + 1);
      } else if (e.key === 'ArrowLeft' || e.key === 'a' || e.key === 'A') {
        e.preventDefault();
        this.goToPage(this.currentPage - 1);
      } else if (e.key === 'PageDown') {
        e.preventDefault();
        this.goToPage(this.currentPage + 10);
      } else if (e.key === 'PageUp') {
        e.preventDefault();
        this.goToPage(this.currentPage - 10);
      }
    };
    window.addEventListener('keydown', this.keyHandler);

    this.render();
  }

  private goToPage(next: number): void {
    const clamped = Math.max(0, Math.min(PAGES_PER_BOOK - 1, next));
    if (clamped === this.currentPage) return;
    this.currentPage = clamped;
    this.render();
  }

  private render(): void {
    const pageStr = this.opts.callbacks.getPage(this.currentPage);
    const lines = splitPageLines(pageStr);
    const matches = this.highlightWords ? scanAccidentalWords(pageStr) : [];
    const uniqueWords = Array.from(new Set(matches.map((m) => m.word))).sort(
      (a, b) => b.length - a.length
    );

    this.opts.callbacks.onPageChanged(this.currentPage, uniqueWords);

    // Build highlighted 40-line HTML strictly preserving every space & column
    const renderedLines: string[] = [];
    for (let l = 0; l < LINES_PER_PAGE; l++) {
      const lineStart = l * CHARS_PER_LINE;
      const lineEnd = lineStart + CHARS_PER_LINE;
      const lineText = lines[l];

      let lineHtml = '';
      if (!this.highlightWords || matches.length === 0) {
        lineHtml = escapeHtml(lineText);
      } else {
        let cursor = lineStart;
        for (const m of matches) {
          if (m.end <= lineStart) continue;
          if (m.start >= lineEnd) break;
          const s = Math.max(m.start, lineStart);
          const e = Math.min(m.end, lineEnd);
          if (s > cursor) {
            lineHtml += escapeHtml(pageStr.slice(cursor, s));
          }
          lineHtml += `<span class="word-hit">${escapeHtml(pageStr.slice(s, e))}</span>`;
          cursor = e;
        }
        if (cursor < lineEnd) {
          lineHtml += escapeHtml(pageStr.slice(cursor, lineEnd));
        }
      }

      const numPrefix = this.showRuler
        ? `<span class="folio-line-num">${String(l + 1).padStart(2, '0')} </span>`
        : '';
      renderedLines.push(numPrefix + lineHtml);
    }

    const addrText = this.opts.address
      ? formatAddressCompact(this.opts.address)
      : 'Pregenerated Life Story Archive';

    const spinePart = this.opts.spineText
      ? ` · Spine: "${escapeHtml(this.opts.spineText)}"`
      : '';

    let archiveBannerHtml = '';
    if (this.opts.mode === 'life-story-archive' && this.opts.lifeStoryForArchive) {
      const v = verifyLifeStory(this.opts.lifeStoryForArchive);
      archiveBannerHtml = `
        <div style="display:flex;align-items:center;gap:10px;flex-wrap:wrap;margin-bottom:10px;">
          <span class="verify-badge">
            VERIFIED: ${v.pageCount} pages × ${LINES_PER_PAGE} lines × ${CHARS_PER_LINE} chars = ${v.totalChars.toLocaleString()} chars · 29-symbol alphabet ${v.valid ? 'PASS' : 'FAIL'}
          </span>
          <button class="btn btn-sm" id="btn-export-raw">Download Raw .txt (1.31 MB)</button>
          <button class="btn btn-sm" id="btn-export-paged">Download Paged .txt</button>
        </div>
      `;
    }

    const satchelBtnLabel = this.isInSatchel
      ? 'Return to Shelf (Remove from Satchel)'
      : this.opts.satchelFull
        ? 'Satchel Full (6/6)'
        : 'Take Book into Satchel';

    this.root.innerHTML = `
      <div class="book-modal">
        <div class="book-topbar">
          <div>
            <div class="book-meta-title">${escapeHtml(this.opts.title)}</div>
            <div class="book-meta-addr">${escapeHtml(addrText)}${spinePart}</div>
          </div>
          <div style="display:flex;gap:8px;align-items:center;flex-wrap:wrap;">
            <button class="btn btn-sm" id="btn-toggle-ruler">${this.showRuler ? 'Hide 80×40 Ruler' : 'Show 80×40 Ruler'}</button>
            ${
              this.opts.mode === 'library'
                ? `<button class="btn btn-sm" id="btn-toggle-words">${this.highlightWords ? 'Word Scan: ON' : 'Word Scan: OFF'}</button>`
                : ''
            }
            <button class="btn btn-sm btn-primary" id="btn-close-book">Close [E / Esc]</button>
          </div>
        </div>

        <div class="book-stage">
          ${archiveBannerHtml}
          <div class="folio-sheet">
            <div class="folio-header-row">
              <span>PAGE ${this.currentPage + 1} OF ${PAGES_PER_BOOK}</span>
              <span>${LINES_PER_PAGE} LINES × ${CHARS_PER_LINE} CHARS (3,200 / PAGE)</span>
            </div>
            ${
              this.showRuler
                ? `<div class="folio-ruler-top">${escapeHtml(buildColumnRuler(true))}</div>`
                : ''
            }
            <div class="folio-grid">${renderedLines.join('\n')}</div>
          </div>
          ${
            this.opts.mode === 'library' && this.highlightWords
              ? `<div class="book-word-strip">${
                  uniqueWords.length > 0
                    ? `Accidental English words on this page (${uniqueWords.length}): <strong>${escapeHtml(uniqueWords.slice(0, 14).join(', '))}</strong>`
                    : 'No accidental English words (3+ letters) crystallized on this page.'
                }</div>`
              : ''
          }
        </div>

        <div class="book-controls">
          <div class="page-nav">
            <button class="btn btn-sm" id="pg-first" ${this.currentPage === 0 ? 'disabled' : ''}>|&lt;</button>
            <button class="btn btn-sm" id="pg-m10" ${this.currentPage === 0 ? 'disabled' : ''}>-10</button>
            <button class="btn btn-sm" id="pg-prev" ${this.currentPage === 0 ? 'disabled' : ''}>&larr; Prev</button>
            <input type="number" class="page-jump-input" id="pg-input" min="1" max="${PAGES_PER_BOOK}" value="${this.currentPage + 1}" />
            <span style="font-family:var(--mono);font-size:11px;color:var(--ink-muted);">/ ${PAGES_PER_BOOK}</span>
            <button class="btn btn-sm" id="pg-next" ${this.currentPage === PAGES_PER_BOOK - 1 ? 'disabled' : ''}>Next &rarr;</button>
            <button class="btn btn-sm" id="pg-p10" ${this.currentPage === PAGES_PER_BOOK - 1 ? 'disabled' : ''}>+10</button>
            <button class="btn btn-sm" id="pg-last" ${this.currentPage === PAGES_PER_BOOK - 1 ? 'disabled' : ''}>&gt;|</button>
          </div>

          ${
            this.opts.mode === 'library'
              ? `<div style="display:flex;gap:8px;flex-wrap:wrap;">
                  <button class="btn btn-sm" id="btn-bookmark">Bookmark Page</button>
                  <button class="btn btn-sm btn-primary" id="btn-satchel" ${!this.isInSatchel && this.opts.satchelFull ? 'disabled' : ''}>${satchelBtnLabel}</button>
                </div>`
              : ''
          }
        </div>
      </div>
    `;

    // Wire events
    this.root.querySelector('#btn-close-book')?.addEventListener('click', () => this.close());
    this.root.querySelector('#btn-toggle-ruler')?.addEventListener('click', () => {
      this.showRuler = !this.showRuler;
      this.render();
    });
    this.root.querySelector('#btn-toggle-words')?.addEventListener('click', () => {
      this.highlightWords = !this.highlightWords;
      this.render();
    });

    this.root.querySelector('#pg-first')?.addEventListener('click', () => this.goToPage(0));
    this.root.querySelector('#pg-m10')?.addEventListener('click', () => this.goToPage(this.currentPage - 10));
    this.root.querySelector('#pg-prev')?.addEventListener('click', () => this.goToPage(this.currentPage - 1));
    this.root.querySelector('#pg-next')?.addEventListener('click', () => this.goToPage(this.currentPage + 1));
    this.root.querySelector('#pg-p10')?.addEventListener('click', () => this.goToPage(this.currentPage + 10));
    this.root.querySelector('#pg-last')?.addEventListener('click', () => this.goToPage(PAGES_PER_BOOK - 1));

    const pgInput = this.root.querySelector<HTMLInputElement>('#pg-input');
    pgInput?.addEventListener('change', () => {
      const val = parseInt(pgInput.value, 10);
      if (!Number.isNaN(val)) {
        this.goToPage(val - 1);
      }
    });

    this.root.querySelector('#btn-satchel')?.addEventListener('click', () => {
      if (this.opts.callbacks.onTakeOrDropSatchel) {
        this.isInSatchel = this.opts.callbacks.onTakeOrDropSatchel();
        this.render();
      }
    });

    this.root.querySelector('#btn-bookmark')?.addEventListener('click', () => {
      const label = window.prompt(
        'Short label for this bookmark (optional):',
        `Page ${this.currentPage + 1} curiosity`
      );
      if (label === null) return;
      const note = window.prompt('Personal note (optional):', '') ?? '';
      this.opts.callbacks.onSaveBookmark?.(this.currentPage + 1, label.trim() || 'Marked Volume', note.trim());
    });

    if (this.opts.mode === 'life-story-archive' && this.opts.lifeStoryForArchive) {
      const story = this.opts.lifeStoryForArchive;
      this.root.querySelector('#btn-export-raw')?.addEventListener('click', () => {
        downloadTextFile(
          `life-story-${story.profile.firstName}-${story.profile.lastName}-410x40x80.txt`,
          exportLifeStoryAsText(story, false)
        );
      });
      this.root.querySelector('#btn-export-paged')?.addEventListener('click', () => {
        downloadTextFile(
          `life-story-${story.profile.firstName}-${story.profile.lastName}-paged.txt`,
          exportLifeStoryAsText(story, true)
        );
      });
    }
  }

  close(): void {
    window.removeEventListener('keydown', this.keyHandler);
    this.root.remove();
    this.opts.callbacks.onClose();
  }
}

function downloadTextFile(filename: string, content: string): void {
  const blob = new Blob([content], { type: 'text/plain;charset=utf-8' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}
