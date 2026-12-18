// Forginator v0.3.0 Pure Rust WASM Host Bridge + Package & Dual-Brain Controller
// /humanizer + /unslop + /ui-ux-pro-max-skill (0 emojis, 0 exclamation marks, mobile 4-tab dock)
(() => {
  const $ = (sel) => document.querySelector(sel);
  const $$ = (sel) => [...document.querySelectorAll(sel)];
  const enc = new TextEncoder();
  const dec = new TextDecoder();

  const DEFAULT_BRAIN_CATALOG = {
    server_status: {
      agy_cli_installed: false,
      gemini_cli_installed: false,
      gemini_api_configured: false,
      claude_cli_installed: false,
      claude_api_configured: false,
      live_sources: [],
    },
    families: [
      {
        id: 'gemini',
        label: 'Gemini (AGY · Gemini CLI · API)',
        models: [
          { id: 'gemini-4-carbon', label: 'Gemini 4 Carbon (최상위 심층 설계)' },
          { id: 'gemini-4-neon', label: 'Gemini 4 Neon (균형 정밀 분석)' },
          { id: 'gemini-4-argon', label: 'Gemini 4 Argon (구조 · 엔지니어링)' },
          { id: 'gemini-4-hydrogen', label: 'Gemini 4 Hydrogen (고속 일상 검토)' },
          { id: 'gemini-helium', label: 'Gemini Helium (초고속 경량)' },
          { id: 'gemini-3.5-flash', label: 'Gemini 3.5 Flash (Gemini CLI 호환)' },
        ],
        efforts: [
          { id: 'low', label: 'Low (경량 · 빠른 응답)' },
          { id: 'middle', label: 'Middle (표준 · 균형 추론)' },
          { id: 'high', label: 'High (심층 · 다단계 정밀 검증)' },
          { id: 'extreme', label: 'Extreme (초심층 · XHigh 추론)' },
        ],
      },
      {
        id: 'claude',
        label: 'Claude (Claude CLI · API)',
        models: [
          { id: 'claude-fable-5-2', label: 'Claude Fable 5.2 (최상위 초장기 추론 · fable)' },
          { id: 'claude-opus-5-5', label: 'Claude Opus 5.5 (대규모 구조 감사 · opus)' },
          { id: 'claude-sonnet-5-5', label: 'Claude Sonnet 5.5 (고속 정밀 균형 · sonnet)' },
          { id: 'claude-haiku-5-5', label: 'Claude Haiku 5.5 (빠른 규칙 점검 · haiku)' },
          { id: 'opusplan', label: 'Claude OpusPlan (CLI 설계 플래닝 · opusplan)' },
        ],
        efforts: [
          { id: 'low', label: 'Low (경량 · --effort low)' },
          { id: 'middle', label: 'Middle (표준 · --effort medium)' },
          { id: 'high', label: 'High (심층 · --effort high)' },
          { id: 'extreme', label: 'Extreme (초심층 · --effort xhigh / ultrathink)' },
          { id: 'max', label: 'Max (최대 한계 추론 · --effort max)' },
        ],
      },
    ],
  };

  let wasm = null;
  let state = {
    me: null,
    gate: { setup_required: false, signup_open: false, closed_vault_locked: true },
    packages: [],
    selectedPackageId: 'game-studio',
    templates: [],
    assetPresets: [],
    samplePackageJson: '',
    selectedTemplate: null,
    brainCatalog: DEFAULT_BRAIN_CATALOG,
    brainKeys: null,
    securityStatus: null,
    mcpStatus: null,
    teamData: { is_owner: false, members: [] },
    brainChoice: {
      family: localStorage.getItem('forgi-brain-family') || 'gemini',
      geminiModel: localStorage.getItem('forgi-model-gemini-v4') || 'gemini-4-neon',
      claudeModel: localStorage.getItem('forgi-model-claude-v5') || 'claude-opus-5-5',
      geminiEffort: localStorage.getItem('forgi-effort-gemini') || 'high',
      claudeEffort: localStorage.getItem('forgi-effort-claude') || 'high',
    },
    docs: [],
    todos: [],
    authoring: { projects: [], request_sheets: [] },
    activeProjectAb: '01',
    activeRequestCode: null,
    editorViewMode: 'raw',
    activeDocId: null,
    activeNav: 'author',
    activeSubtab: 'items',
    filterKind: 'all',
  };

  async function bootWasm() {
    try {
      const resp = await fetch('/assets/spec_wasm.wasm');
      const buf = await resp.arrayBuffer();
      const { instance } = await WebAssembly.instantiate(buf, {});
      wasm = instance.exports;
      $('#wasm-status').textContent = 'Rust WASM 가동';
    } catch (_) {
      $('#wasm-status').textContent = '서버 파서 모드';
    }
  }

  function analyzeWithWasm(md) {
    if (!wasm) {
      const approx = md.length;
      return {
        tokens: approx,
        band_key: approx < 4000 ? 'under' : approx <= 10000 ? 'optimal' : 'over',
        band_label: approx < 4000 ? '초안 단계 (4,000토큰 미만)' : '적정 분량 (4,000 ~ 10,000토큰)',
        progress_pct: Math.min(100, Math.round((approx / 10000) * 100)),
        review_count: 0,
        pending_count: 0,
      };
    }
    const bytes = enc.encode(md);
    const ptr = wasm.wasm_alloc(bytes.length || 1);
    new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
    const outLen = wasm.wasm_analyze_markdown(ptr, bytes.length);
    wasm.wasm_free(ptr, bytes.length || 1);
    const outPtr = wasm.wasm_out_ptr();
    const jsonStr = dec.decode(new Uint8Array(wasm.memory.buffer, outPtr, outLen));
    return JSON.parse(jsonStr);
  }

  async function api(path, opts = {}) {
    const headers = Object.assign({ 'Content-Type': 'application/json' }, opts.headers || {});
    let res;
    try {
      res = await fetch(path, Object.assign({}, opts, { headers }));
    } catch (_) {
      throw new Error('서버와 통신하지 못했습니다. 잠시 후 다시 눌러 주세요.');
    }
    if (res.status === 204) return null;
    const isJson = (res.headers.get('content-type') || '').includes('application/json');
    const body = isJson ? await res.json() : await res.text();
    if (!res.ok) {
      throw new Error((body && body.error) || (typeof body === 'string' ? body : '요청을 처리하지 못했습니다'));
    }
    return body;
  }

  function notify(msg, isErr = false) {
    const box = $('#global-msg');
    if (!box) return;
    box.hidden = !msg;
    box.className = isErr ? 'alert alert-err' : 'alert alert-ok';
    box.textContent = msg || '';
  }

  function esc(s) {
    return String(s ?? '').replace(/[&<>"']/g, (c) => ({
      '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;'
    }[c]));
  }

  function initTheme() {
    const saved = localStorage.getItem('forgi-theme') || 'light';
    document.documentElement.setAttribute('data-theme', saved);
    $('#theme-toggle').onclick = () => {
      const next = document.documentElement.getAttribute('data-theme') === 'dark' ? 'light' : 'dark';
      document.documentElement.setAttribute('data-theme', next);
      localStorage.setItem('forgi-theme', next);
    };
  }

  function applyAuthGateUI() {
    const signupBtn = $('#signup-btn');
    const loginBtn = $('#login-submit-btn');
    const hint = $('#auth-gate-hint');
    if (state.gate.setup_required) {
      signupBtn.hidden = false;
      signupBtn.textContent = '초기 오너 계정 등록';
      signupBtn.className = 'btn-primary';
      loginBtn.className = '';
      hint.textContent = '처음 기동된 저장소입니다. 첫 계정을 등록하면 외부 임의 가입이 자동으로 잠깁니다.';
    } else if (state.gate.signup_open) {
      signupBtn.hidden = false;
      signupBtn.textContent = '새 계정 등록';
      signupBtn.className = '';
      loginBtn.className = 'btn-primary';
      hint.textContent = '인증된 계정마다 기획 문서와 패키지가 분리되어 저장됩니다.';
    } else {
      signupBtn.hidden = true;
      loginBtn.className = 'btn-primary';
      hint.textContent = '폐쇄형 기획서 저장소입니다. 등록된 계정 인증 없이는 문서를 열람하거나 내려받을 수 없습니다.';
    }
  }

  function switchNav(nav) {
    state.activeNav = nav;
    $$('[data-nav]').forEach((b) => b.setAttribute('aria-current', b.dataset.nav === nav ? 'page' : 'false'));
    ['author', 'docs', 'ox', 'mcp'].forEach((id) => {
      const el = $(`#pane-${id}`);
      if (el) el.hidden = id !== nav;
    });
    if (nav === 'docs') renderDocsPane();
    if (nav === 'ox') renderOxPane();
    if (nav === 'mcp') refreshMcpControlPlane();
  }

  // ── Pluggable Domain Packages & Templates ─────────────────────
  function renderPackageAndTemplates() {
    const pkgSel = $('#pkg-select');
    if (state.packages.length) {
      if (!state.packages.some((p) => p.id === state.selectedPackageId)) {
        state.selectedPackageId = state.packages[0].id;
      }
      pkgSel.innerHTML = state.packages.map((p) =>
        `<option value="${esc(p.id)}" ${p.id === state.selectedPackageId ? 'selected' : ''}>${esc(p.name)}</option>`
      ).join('');
      pkgSel.onchange = () => {
        state.selectedPackageId = pkgSel.value;
        $('#draft-md').value = '';
        syncTemplatesToPackage();
      };
      syncTemplatesToPackage();
    }
  }

  function syncTemplatesToPackage() {
    const pkg = state.packages.find((p) => p.id === state.selectedPackageId);
    if (!pkg) return;
    state.templates = pkg.templates || [];
    state.assetPresets = pkg.asset_presets || [];

    const sel = $('#tpl-select');
    sel.innerHTML = state.templates.map((t) =>
      `<option value="${esc(t.id)}">${esc(t.name)} (${esc(t.target_tokens)})</option>`
    ).join('');
    sel.onchange = () => {
      $('#draft-md').value = '';
      selectTemplate(sel.value, true);
    };
    if (state.templates.length) selectTemplate(state.templates[0].id, true);

    const assetBox = $('#asset-builder-box');
    if (pkg.has_asset_builder && state.assetPresets.length) {
      assetBox.hidden = false;
      const psel = $('#asset-preset-select');
      psel.innerHTML = state.assetPresets.map((p) =>
        `<option value="${esc(p.id)}">${esc(p.category)}</option>`
      ).join('');
      psel.onchange = () => applyAssetPreset(psel.value);
      applyAssetPreset(state.assetPresets[0].id);
    } else {
      assetBox.hidden = true;
    }
  }

  function applyAssetPreset(pid) {
    const p = state.assetPresets.find((x) => x.id === pid);
    if (!p) return;
    $('#asset-rule-note').textContent = `${p.title_ko} · ${p.tile_rule}`;
    $('#asset-prompt-box').value = p.prompt_en;
  }

  function currentActiveProject() {
    const projs = state.authoring?.projects || [];
    return projs.find((p) => p.project_ab === state.activeProjectAb) || projs[0] || null;
  }

  function currentActiveRequestSheet() {
    const sheets = (state.authoring?.request_sheets || []).filter(
      (s) => s.project_ab === state.activeProjectAb
    );
    if (!sheets.length) return null;
    return sheets.find((s) => s.code === state.activeRequestCode) || sheets[0];
  }

  function selectTemplate(tid, loadSavedIfPresent = false) {
    const t = state.templates.find((x) => x.id === tid);
    if (!t) return;
    state.selectedTemplate = t;
    const sel = $('#tpl-select');
    if (sel && sel.value !== t.id) sel.value = t.id;

    const pkg = state.packages.find((p) => p.id === state.selectedPackageId);
    const pkgTag = pkg ? `[${pkg.category_label}] ` : '';
    $('#tpl-summary').textContent = `${pkgTag}${t.role} · ${t.summary}`;

    const container = $('#tpl-fields');
    container.innerHTML = t.fields.map((f, idx) => `
      <div class="section-card">
        <h3>${esc(f.heading)}</h3>
        <p class="hint">${esc(f.prompt_hint)}</p>
        <div class="chip-list">
          ${f.autocomplete.map((ac, k) => {
            const cleanAc = ac.replace(/^[-*]\s+\[[ xX]\]\s*/, '');
            return `<button type="button" class="chip-btn" data-ac="${idx}:${k}">+ ${esc(cleanAc.slice(0, 52))}${cleanAc.length > 52 ? '...' : ''}</button>`;
          }).join('')}
          <button type="button" class="btn-quiet" data-ex="${idx}">예시보기</button>
        </div>
        <div id="ex-box-${idx}" class="example-drawer" hidden>${esc(f.example)}</div>
      </div>
    `).join('');

    container.querySelectorAll('[data-ac]').forEach((btn) => {
      btn.onclick = () => {
        const [fi, ki] = btn.dataset.ac.split(':').map(Number);
        const clause = t.fields[fi].autocomplete[ki];
        const heading = `## ${t.fields[fi].heading}`;
        const editor = $('#draft-md');
        if (!editor.value.includes(heading)) {
          editor.value = `${editor.value.trimEnd()}\n\n${heading}\n${clause}\n`;
        } else {
          editor.value = `${editor.value.trimEnd()}\n${clause}\n`;
        }
        updateLiveGauge();
      };
    });

    container.querySelectorAll('[data-ex]').forEach((btn) => {
      btn.onclick = () => {
        const box = $(`#ex-box-${btn.dataset.ex}`);
        box.hidden = !box.hidden;
      };
    });

    const proj = currentActiveProject();
    const savedDoc = proj
      ? state.docs.find((d) => d.project_ab === proj.project_ab && d.template_cd === t.code)
      : null;

    if (loadSavedIfPresent && savedDoc) {
      $('#draft-md').value = savedDoc.clean_md || '';
      state.activeDocId = savedDoc.id;
      renderSidebarAndMobileDocs();
    } else if (!$('#draft-md').value.trim()) {
      const pTitle = ($('#project-title-input')?.value || proj?.title || '신규프로젝트').trim();
      const ver = currentActiveRequestSheet()?.version_label || 'v.0.0.01';
      const prefix = t.file_prefix || t.name.replace(/\(초안\)$/, '');
      const skeleton = `# ${prefix}_${pTitle}_${ver}(초안)\n\n` +
        t.fields.map((f) => `## ${f.heading}\n${f.autocomplete[0] || '- [ ] 요구사항을 입력합니다'}\n`).join('\n');
      $('#draft-md').value = skeleton;
    }

    renderProjectSuiteCards();
    syncAuthoringScopeHint();
    updateLiveGauge();
  }

  // ── Safe Structured Markdown Renderer (구문보기 문서 전환) ──────────
  function formatInlineMarkdown(raw) {
    let html = esc(raw);
    html = html.replace(/`([^`]+)`/g, '<code>$1</code>');
    html = html.replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
    html = html.replace(/\[(P0|P1|P2)\]/g, '<span class="tag mono">$1</span>');
    html = html.replace(/\[(미결|NEEDS INPUT[^\]]*)\]/g, '<span class="tag pending">$1</span>');
    return html;
  }

  function renderStructuredMarkdown(md) {
    const src = String(md || '').replace(/\r\n/g, '\n').trim();
    if (!src) {
      return '<p class="hint">표시할 기획서 마크다운 내용이 아직 없습니다.</p>';
    }
    const lines = src.split('\n');
    const out = [];
    let i = 0;

    while (i < lines.length) {
      const rawLine = lines[i];
      const trimmed = rawLine.trim();

      if (!trimmed) {
        i += 1;
        continue;
      }

      // Fenced code block
      if (trimmed.startsWith('```')) {
        const codeLines = [];
        i += 1;
        while (i < lines.length && !lines[i].trim().startsWith('```')) {
          codeLines.push(esc(lines[i]));
          i += 1;
        }
        if (i < lines.length) i += 1;
        out.push(`<pre><code>${codeLines.join('\n')}</code></pre>`);
        continue;
      }

      // Headings
      const hMatch = trimmed.match(/^(#{1,4})\s+(.+)$/);
      if (hMatch) {
        const lvl = hMatch[1].length;
        const tag = `h${Math.min(4, lvl)}`;
        out.push(`<${tag}>${formatInlineMarkdown(hMatch[2])}</${tag}>`);
        i += 1;
        continue;
      }

      // Horizontal rule
      if (/^(-{3,}|\*{3,})$/.test(trimmed)) {
        out.push('<hr>');
        i += 1;
        continue;
      }

      // Markdown Pipe Table
      if (trimmed.startsWith('|') && i + 1 < lines.length && /^\|\s*[-:]+/.test(lines[i + 1].trim())) {
        const parseCells = (row) =>
          row.trim().replace(/^\|/, '').replace(/\|$/, '').split('|').map((c) => c.trim());
        const headers = parseCells(trimmed);
        i += 2; // skip header + separator
        const bodyRows = [];
        while (i < lines.length && lines[i].trim().startsWith('|')) {
          bodyRows.push(parseCells(lines[i]));
          i += 1;
        }
        out.push(
          `<div class="md-table-wrap"><table><thead><tr>${headers
            .map((h) => `<th>${formatInlineMarkdown(h)}</th>`)
            .join('')}</tr></thead><tbody>${bodyRows
            .map((r) => `<tr>${r.map((c) => `<td>${formatInlineMarkdown(c)}</td>`).join('')}</tr>`)
            .join('')}</tbody></table></div>`
        );
        continue;
      }

      // Blockquote
      if (trimmed.startsWith('>')) {
        const qLines = [];
        while (i < lines.length && lines[i].trim().startsWith('>')) {
          qLines.push(formatInlineMarkdown(lines[i].trim().replace(/^>\s?/, '')));
          i += 1;
        }
        out.push(`<blockquote>${qLines.join('<br>')}</blockquote>`);
        continue;
      }

      // Checklist (- [ ] / - [x])
      if (/^[-*]\s+\[[ xX]\]\s+/.test(trimmed)) {
        const items = [];
        while (i < lines.length && /^[-*]\s+\[[ xX]\]\s+/.test(lines[i].trim())) {
          const cur = lines[i].trim();
          const done = /^[-*]\s+\[[xX]\]/.test(cur);
          const body = cur.replace(/^[-*]\s+\[[ xX]\]\s+/, '');
          const isPending = body.includes('[미결]') || body.includes('[NEEDS INPUT');
          items.push(
            `<li class="md-check-item ${isPending ? 'is-pending' : ''}"><span class="md-check-box">${
              done ? '[완료]' : isPending ? '[미결]' : '[검토]'
            }</span><div>${formatInlineMarkdown(body)}</div></li>`
          );
          i += 1;
        }
        out.push(`<ul class="md-check-list">${items.join('')}</ul>`);
        continue;
      }

      // Unordered list
      if (/^[-*•]\s+/.test(trimmed)) {
        const items = [];
        while (
          i < lines.length &&
          /^[-*•]\s+/.test(lines[i].trim()) &&
          !/^[-*]\s+\[[ xX]\]\s+/.test(lines[i].trim())
        ) {
          items.push(`<li>${formatInlineMarkdown(lines[i].trim().replace(/^[-*•]\s+/, ''))}</li>`);
          i += 1;
        }
        out.push(`<ul>${items.join('')}</ul>`);
        continue;
      }

      // Ordered list
      if (/^\d+\.\s+/.test(trimmed)) {
        const items = [];
        while (i < lines.length && /^\d+\.\s+/.test(lines[i].trim())) {
          items.push(`<li>${formatInlineMarkdown(lines[i].trim().replace(/^\d+\.\s+/, ''))}</li>`);
          i += 1;
        }
        out.push(`<ol>${items.join('')}</ol>`);
        continue;
      }

      // Paragraph
      const pLines = [];
      while (
        i < lines.length &&
        lines[i].trim() &&
        !lines[i].trim().startsWith('#') &&
        !lines[i].trim().startsWith('```') &&
        !lines[i].trim().startsWith('|') &&
        !lines[i].trim().startsWith('>') &&
        !/^[-*•]\s+/.test(lines[i].trim()) &&
        !/^\d+\.\s+/.test(lines[i].trim())
      ) {
        pLines.push(formatInlineMarkdown(lines[i].trim()));
        i += 1;
      }
      if (pLines.length) {
        out.push(`<p>${pLines.join('<br>')}</p>`);
      } else {
        i += 1;
      }
    }
    return out.join('');
  }

  function setEditorViewMode(mode) {
    state.editorViewMode = mode === 'rendered' ? 'rendered' : 'raw';
    const rawBtn = $('#mode-raw-btn');
    const renBtn = $('#mode-render-btn');
    const rawBox = $('#draft-md');
    const renBox = $('#doc-rendered-view');
    if (!rawBtn || !renBtn || !rawBox || !renBox) return;

    const isRendered = state.editorViewMode === 'rendered';
    rawBtn.setAttribute('aria-selected', String(!isRendered));
    renBtn.setAttribute('aria-selected', String(isRendered));
    rawBox.hidden = isRendered;
    renBox.hidden = !isRendered;
    if (isRendered) {
      renBox.innerHTML = renderStructuredMarkdown(rawBox.value);
    }
  }

  function updateLiveGauge() {
    const md = $('#draft-md').value;
    const res = analyzeWithWasm(md);
    $('#gauge-tokens').textContent = `${res.tokens.toLocaleString()} 토큰`;
    $('#gauge-band').textContent = res.band_label;
    $('#gauge-counts').textContent = `검토 ${res.review_count} · 미결 ${res.pending_count}`;
    const fill = $('#gauge-fill');
    fill.style.width = `${res.progress_pct}%`;
    fill.dataset.band = res.band_key;
    if (state.editorViewMode === 'rendered') {
      const renBox = $('#doc-rendered-view');
      if (renBox) renBox.innerHTML = renderStructuredMarkdown(md);
    }
  }

  // ── 5줄 단위 자동 확장(+5칸 스텝) 산문 요청서 대화창 & 작성방 컨트롤러 ──
  function syncProseRowsStepFive() {
    const ta = $('#request-prose-input');
    const meta = $('#request-rows-meta');
    if (!ta) return;

    const val = ta.value || '';
    const explicitLines = val.length === 0 ? 0 : val.split('\n').length;

    // 화면 폭에서 자동 줄바꿈된 실제 시각적 줄 수를 함께 계산
    const cs = window.getComputedStyle(ta);
    const linePx = parseFloat(cs.lineHeight) || 24;
    const padPx = (parseFloat(cs.paddingTop) || 10) + (parseFloat(cs.paddingBottom) || 10);
    const prevRows = ta.rows;
    ta.rows = 1;
    ta.style.height = 'auto';
    const measuredLines = val.length === 0
      ? 0
      : Math.max(1, Math.round((ta.scrollHeight - padPx) / linePx));
    ta.style.height = '';

    const filledLines = Math.max(explicitLines, measuredLines);
    // 5줄 단위로 줄이 꽉 차면(5, 10, 15...) 아래로 5칸씩 늘어나는 스텝 구조
    const targetRows = filledLines < 5
      ? 5
      : (Math.floor(filledLines / 5) + 1) * 5;

    ta.rows = targetRows || prevRows || 5;
    if (meta) {
      meta.textContent = filledLines === 0
        ? '대화창 5줄 (꽉 차면 +5칸씩 자동 확장)'
        : `대화창 ${ta.rows}줄 (${filledLines}줄 입력됨 · 5줄 단위 자동 확장)`;
    }
  }

  function syncAuthoringScopeHint() {
    const tpl = state.selectedTemplate;
    const proj = currentActiveProject();
    const hint = $('#request-scope-hint');
    const directBtn = $('#direct-replace-request-btn');
    if (!tpl || !hint) return;

    const cd = tpl.code || '00';
    const existingDoc = proj
      ? state.docs.find((d) => d.project_ab === proj.project_ab && d.template_cd === cd)
      : null;

    if (cd === '00') {
      const anySubExisting = proj
        ? state.docs.some((d) => d.project_ab === proj.project_ab && d.template_cd && d.template_cd !== '00')
        : false;
      hint.textContent = anySubExisting
        ? 'CD=00 (개요 허브) · 실행 시 기존 하위 문서들은 OX 수정안으로 상정되고 미생성 문서는 즉시 채워집니다'
        : 'CD=00 (개요 허브) · 실행 시 00~06 전체 초안 묶음을 한 번에 작성합니다';
      if (directBtn) directBtn.hidden = !anySubExisting;
    } else if (existingDoc) {
      hint.textContent = `CD=${cd} · 이미 작성된 문서(${existingDoc.version_label || '초안'})가 있어 OX 수정안으로 먼저 상정하고 00 버전표를 갱신합니다`;
      if (directBtn) directBtn.hidden = false;
    } else {
      hint.textContent = `CD=${cd} · 첫 초안을 마크다운 본문에 바로 채우고 00_개요 버전표를 자동 갱신합니다`;
      if (directBtn) directBtn.hidden = true;
    }
  }

  function renderProjectSuiteCards() {
    const box = $('#project-suite-cards');
    const badge = $('#suite-project-badge');
    if (!box) return;
    const proj = currentActiveProject();
    if (badge && proj) {
      badge.textContent = `AB=${proj.project_ab} · ${proj.title}`;
    }

    box.innerHTML = (state.templates || []).map((t) => {
      const cd = t.code || '00';
      const doc = proj
        ? state.docs.find((d) => d.project_ab === proj.project_ab && d.template_cd === cd)
        : null;
      const isCur = state.selectedTemplate && state.selectedTemplate.id === t.id;
      const shortLabel = (t.file_prefix || t.name).replace(/^\d+_/, '').split('<')[0].replace(/_$/, '');
      const oxCnt = doc?.counts?.ox_pending || 0;
      const statusText = oxCnt > 0
        ? `OX ${oxCnt}`
        : doc
        ? (doc.version_label || '저장됨')
        : '미생성';
      const tagClass = oxCnt > 0 ? 'tag pending' : doc ? 'tag' : 'mono hint';
      return `
        <button type="button" class="suite-card" data-suite-tpl="${esc(t.id)}" aria-pressed="${isCur}">
          <span class="suite-card-top">
            <span class="mono">CD=${esc(cd)}</span>
            <span class="${tagClass}">${esc(statusText)}</span>
          </span>
          <span class="suite-card-name">${esc(cd)}_${esc(shortLabel)}</span>
        </button>
      `;
    }).join('');

    box.querySelectorAll('[data-suite-tpl]').forEach((btn) => {
      btn.onclick = () => {
        $('#draft-md').value = '';
        selectTemplate(btn.dataset.suiteTpl, true);
      };
    });
  }

  function renderAuthoringRoom(preserveTyping = false) {
    const projs = state.authoring?.projects || [];
    const projSel = $('#project-select');
    const titleIn = $('#project-title-input');
    const noteSel = $('#request-note-select');
    if (!projSel || !noteSel) return;

    if (projs.length && !projs.some((p) => p.project_ab === state.activeProjectAb)) {
      state.activeProjectAb = projs[0].project_ab;
    }
    const proj = currentActiveProject();

    projSel.innerHTML = projs.map((p) =>
      `<option value="${esc(p.project_ab)}" ${p.project_ab === state.activeProjectAb ? 'selected' : ''}>[${esc(p.project_ab)}] ${esc(p.title)}</option>`
    ).join('');
    projSel.onchange = () => {
      state.activeProjectAb = projSel.value;
      state.activeRequestCode = null;
      const nextProj = currentActiveProject();
      if (nextProj && nextProj.package_id && nextProj.package_id !== state.selectedPackageId) {
        state.selectedPackageId = nextProj.package_id;
        renderPackageAndTemplates();
      }
      renderAuthoringRoom(false);
      if (state.selectedTemplate) {
        $('#draft-md').value = '';
        selectTemplate(state.selectedTemplate.id, true);
      }
    };

    if (proj && titleIn && !preserveTyping) {
      titleIn.value = proj.title;
    }

    const sheets = (state.authoring?.request_sheets || []).filter(
      (s) => s.project_ab === state.activeProjectAb
    );
    if (sheets.length && !sheets.some((s) => s.code === state.activeRequestCode)) {
      state.activeRequestCode = sheets[0].code;
    }
    const sheet = currentActiveRequestSheet();

    const statusKo = (st) =>
      st === 'applied' ? '본문 반영됨' : st === 'ox_pending' ? 'OX 결재 대기' : '초안 작성 중';

    noteSel.innerHTML = sheets.map((s) =>
      `<option value="${esc(s.code)}" ${sheet && s.code === sheet.code ? 'selected' : ''}>${esc(s.version_label)} · ${esc(s.code)} (CD=${esc(s.template_cd)} · ${statusKo(s.status)})</option>`
    ).join('');
    noteSel.onchange = () => {
      state.activeRequestCode = noteSel.value;
      renderAuthoringRoom(false);
    };

    if (sheet) {
      $('#req-code-pill').textContent = sheet.code;
      const stTag = $('#req-status-tag');
      stTag.textContent = statusKo(sheet.status);
      stTag.className = sheet.status === 'applied' ? 'tag' : 'tag pending';
      $('#req-file-preview').textContent = sheet.file_name;
      $('#export-request-link').href = `/api/requests/${encodeURIComponent(sheet.code)}/export`;

      if (!preserveTyping) {
        $('#request-prose-input').value = sheet.prose_md || '';
        syncProseRowsStepFive();
      }

      const strip = $('#request-linked-strip');
      if (sheet.linked_changes && sheet.linked_changes.length) {
        strip.hidden = false;
        strip.innerHTML = sheet.linked_changes.map((lc) => `
          <button type="button" class="linked-doc-pill" data-open-linked="${lc.doc_id}" data-linked-mode="${esc(lc.mode)}">
            [${esc(lc.template_cd)}] ${esc(lc.doc_title)} (${lc.mode === 'ox_proposed' ? 'OX 검토 열기' : '본문 보기'})
          </button>
        `).join('');
        strip.querySelectorAll('[data-open-linked]').forEach((btn) => {
          btn.onclick = () => {
            const did = Number(btn.dataset.openLinked);
            const doc = state.docs.find((d) => d.id === did);
            if (!doc) return;
            state.activeDocId = doc.id;
            renderSidebarAndMobileDocs();
            if (btn.dataset.linkedMode === 'ox_proposed') {
              switchNav('ox');
            } else {
              const tpl = state.templates.find((t) => t.code === doc.template_cd);
              if (tpl) selectTemplate(tpl.id, true);
              $('#draft-md').value = doc.clean_md || '';
              updateLiveGauge();
            }
          };
        });
      } else {
        strip.hidden = true;
        strip.innerHTML = '';
      }
    }

    renderProjectSuiteCards();
    syncAuthoringScopeHint();
  }

  // ── 3-Tier Dual Brain Dropdown Controller (Gemini / Claude) ───
  function renderBrainSelectors() {
    const famSel = $('#brain-family');
    const modSel = $('#brain-model');
    const effSel = $('#brain-effort');
    if (!famSel || !modSel || !effSel) return;

    const families = state.brainCatalog.families || DEFAULT_BRAIN_CATALOG.families;
    famSel.innerHTML = families.map((f) =>
      `<option value="${esc(f.id)}" ${f.id === state.brainChoice.family ? 'selected' : ''}>${esc(f.label)}</option>`
    ).join('');

    const syncChildDropdowns = () => {
      const famId = famSel.value === 'gemini' ? 'gemini' : 'claude';
      state.brainChoice.family = famId;
      localStorage.setItem('forgi-brain-family', famId);

      const famObj = families.find((f) => f.id === famId) || families[0];
      const savedModel = famId === 'gemini' ? state.brainChoice.geminiModel : state.brainChoice.claudeModel;
      const savedEffort = famId === 'gemini' ? state.brainChoice.geminiEffort : state.brainChoice.claudeEffort;

      modSel.innerHTML = famObj.models.map((m) =>
        `<option value="${esc(m.id)}" ${m.id === savedModel ? 'selected' : ''}>${esc(m.label)}</option>`
      ).join('');
      if (!famObj.models.some((m) => m.id === modSel.value) && famObj.models.length) {
        modSel.value = famObj.models[0].id;
      }

      effSel.innerHTML = famObj.efforts.map((e) =>
        `<option value="${esc(e.id)}" ${e.id === savedEffort ? 'selected' : ''}>${esc(e.label)}</option>`
      ).join('');
      if (!famObj.efforts.some((e) => e.id === effSel.value) && famObj.efforts.length) {
        effSel.value = famObj.efforts[0].id;
      }

      updateBrainPreviewStrip();
    };

    famSel.onchange = syncChildDropdowns;
    modSel.onchange = () => {
      if (state.brainChoice.family === 'gemini') {
        state.brainChoice.geminiModel = modSel.value;
        localStorage.setItem('forgi-model-gemini-v4', modSel.value);
      } else {
        state.brainChoice.claudeModel = modSel.value;
        localStorage.setItem('forgi-model-claude-v5', modSel.value);
      }
      updateBrainPreviewStrip();
    };
    effSel.onchange = () => {
      if (state.brainChoice.family === 'gemini') {
        state.brainChoice.geminiEffort = effSel.value;
        localStorage.setItem('forgi-effort-gemini', effSel.value);
      } else {
        state.brainChoice.claudeEffort = effSel.value;
        localStorage.setItem('forgi-effort-claude', effSel.value);
      }
      updateBrainPreviewStrip();
    };

    syncChildDropdowns();
  }

  function currentBrainPayload() {
    return {
      family: $('#brain-family')?.value || 'gemini',
      model: $('#brain-model')?.value || 'gemini-4-neon',
      effort: $('#brain-effort')?.value || 'high',
    };
  }

  function updateBrainPreviewStrip() {
    const p = currentBrainPayload();
    const st = state.brainCatalog.server_status || {};
    let cliPreview = '';
    let readiness = '';

    if (p.family === 'gemini') {
      const eff = p.effort === 'extreme' ? 'xhigh' : p.effort === 'middle' ? 'medium' : p.effort;
      if (st.agy_cli_installed) {
        const agySuffix = p.model === 'gemini-4-carbon' && eff === 'xhigh' ? 'high' : eff;
        const agyModel = ['gemini-4-carbon', 'gemini-4-neon', 'gemini-4-hydrogen', 'gemini-helium'].includes(p.model)
          ? `${p.model}-${agySuffix}`
          : p.model;
        cliPreview = `agy -p --model ${agyModel} --effort ${eff}`;
      } else {
        cliPreview = `gemini --model ${p.model} -p (thinkingLevel: ${eff.toUpperCase()})`;
      }
      const ready = st.gemini_cli_installed || st.gemini_api_configured;
      readiness = ready
        ? '서버 Gemini 4 두뇌 연결됨 (키 외부 비노출)'
        : '서버 Gemini 키 미등록 · 실행 시 내장 기준표로 먼저 검토합니다';
    } else {
      const cliAlias = p.model === 'claude-fable-5-2' ? 'fable'
        : p.model === 'claude-opus-5-5' ? 'opus'
        : p.model === 'claude-sonnet-5-5' ? 'sonnet'
        : p.model === 'claude-haiku-5-5' ? 'haiku'
        : p.model === 'opusplan' ? 'opusplan'
        : p.model;
      const cliEff = p.effort === 'extreme' ? 'xhigh (ultrathink)'
        : p.effort === 'middle' ? 'medium'
        : p.effort;
      cliPreview = `claude -p --model ${cliAlias} --effort ${cliEff}`;
      const ready = st.claude_cli_installed || st.claude_api_configured;
      readiness = ready
        ? '서버 Claude 5.5/Fable 두뇌 연결됨 (키 외부 비노출)'
        : '서버 Claude 키 미등록 · 실행 시 내장 기준표로 먼저 검토합니다';
    }

    $('#brain-server-readiness').textContent = readiness;
    $('#brain-cli-preview').textContent = cliPreview;
  }

  // ── Workspace & Document Rendering ────────────────────────────
  async function refreshWorkspace(preserveProseTyping = false) {
    const data = await api('/api/workspace');
    state.docs = data.docs || [];
    state.todos = data.todos || [];
    if (data.authoring) {
      state.authoring = data.authoring;
    }
    if (!state.activeDocId && state.docs.length) {
      state.activeDocId = state.docs[0].id;
    } else if (state.activeDocId && !state.docs.some((d) => d.id === state.activeDocId)) {
      state.activeDocId = state.docs.length ? state.docs[0].id : null;
    }
    renderSidebarAndMobileDocs();
    renderAuthoringRoom(preserveProseTyping);
    if (state.activeNav === 'docs') renderDocsPane();
    if (state.activeNav === 'ox') renderOxPane();
  }

  function renderSidebarAndMobileDocs() {
    const list = $('#doc-nav-list');
    const mobSel = $('#mobile-doc-select');

    if (!state.docs.length) {
      list.innerHTML = '<p class="hint" style="padding:4px 8px;">기획서 작성 탭에서 첫 문서를 저장하면 여기에 나타납니다</p>';
      mobSel.innerHTML = '<option value="">저장된 기획 문서 없음</option>';
    } else {
      list.innerHTML = state.docs.map((d) => `
        <button type="button" class="nav-btn" data-doc="${d.id}" aria-pressed="${d.id === state.activeDocId}">
          <span class="label-text">${esc(d.title)}</span>
          <span class="nav-count">${d.counts.done}/${d.counts.total}</span>
          ${d.counts.ox_pending > 0 ? `<span class="nav-warn">OX ${d.counts.ox_pending}</span>` : ''}
        </button>
      `).join('');

      list.querySelectorAll('[data-doc]').forEach((b) => {
        b.onclick = () => {
          state.activeDocId = Number(b.dataset.doc);
          renderSidebarAndMobileDocs();
          switchNav('docs');
        };
      });

      mobSel.innerHTML = state.docs.map((d) => {
        const oxTxt = d.counts.ox_pending > 0 ? ` · OX ${d.counts.ox_pending}` : '';
        return `<option value="${d.id}" ${d.id === state.activeDocId ? 'selected' : ''}>${esc(d.title)} (${d.counts.done}/${d.counts.total}${oxTxt})</option>`;
      }).join('');
      mobSel.onchange = () => {
        if (!mobSel.value) return;
        state.activeDocId = Number(mobSel.value);
        renderSidebarAndMobileDocs();
        if (state.activeNav === 'author') switchNav('docs');
        else if (state.activeNav === 'docs') renderDocsPane();
        else if (state.activeNav === 'ox') renderOxPane();
      };
    }

    const totalOx = state.docs.reduce((acc, d) => acc + (d.counts.ox_pending || 0), 0);
    $('#nav-ox-badge').textContent = totalOx > 0 ? `${totalOx}` : '';
    const mobBadge = $('#mob-ox-badge');
    if (mobBadge) mobBadge.textContent = totalOx > 0 ? `${totalOx}` : '';
  }

  function renderDocsPane() {
    const doc = state.docs.find((d) => d.id === state.activeDocId);
    if (!doc) {
      $('#active-doc-title').textContent = '선택된 기획 문서 없음';
      $('#active-doc-meta').textContent = '기획서 작성 탭에서 초안을 저장하거나 .md 파일을 불러오면 항목이 정리됩니다';
      $('#items-list').innerHTML = '';
      return;
    }
    const pkg = state.packages.find((p) => p.id === doc.package_id);
    const pkgLabel = pkg ? `${pkg.category_label} · ` : '';
    $('#active-doc-title').textContent = doc.title;
    $('#active-doc-meta').textContent =
      `${pkgLabel}약 ${doc.counts.tokens.toLocaleString()} 토큰 · 검토 ${doc.counts.review} · 미결 ${doc.counts.pending_open} · OX 대기 ${doc.counts.ox_pending}`;
    $('#export-md-link').href = `/api/docs/${doc.id}/export`;

    $$('[data-subtab]').forEach((b) => b.setAttribute('aria-selected', b.dataset.subtab === state.activeSubtab));
    $('#subtab-items').hidden = state.activeSubtab !== 'items';
    const renPane = $('#subtab-rendered');
    if (renPane) renPane.hidden = state.activeSubtab !== 'rendered';
    $('#subtab-source').hidden = state.activeSubtab !== 'source';

    if (state.activeSubtab === 'rendered') {
      const box = $('#docs-rendered-box');
      if (box) box.innerHTML = renderStructuredMarkdown(doc.clean_md || '');
      return;
    }

    if (state.activeSubtab === 'source') {
      $('#source-pre').textContent = doc.clean_md || '';
      return;
    }

    const items = state.todos.filter((t) => {
      if (t.doc_id !== doc.id) return false;
      if (state.filterKind === 'review') return t.kind === 'review';
      if (state.filterKind === 'pending') return t.kind === 'pending';
      return true;
    });

    if (!items.length) {
      $('#items-list').innerHTML = '<li class="empty-guide">조건에 맞는 항목이 없습니다. 위 입력창에서 검토 항목이나 미결 질문을 추가할 수 있습니다.</li>';
      return;
    }

    $('#items-list').innerHTML = items.map((item) => `
      <li class="item-row ${item.kind === 'pending' ? 'pending' : ''} ${item.is_done ? 'done' : ''}">
        <input type="checkbox" class="item-check" data-toggle="${item.id}" ${item.is_done ? 'checked' : ''} aria-label="완료 표시">
        <div class="item-body">
          <div class="item-meta">
            <span class="tag ${item.kind === 'pending' ? 'pending' : ''}">${item.kind === 'pending' ? '미결' : '검토'}</span>
            ${item.code ? `<span class="mono">${esc(item.code)}</span>` : ''}
            ${item.section ? `<span>${esc(item.section)}</span>` : ''}
          </div>
          <div class="item-title">${esc(item.title)}</div>
          ${item.note ? `<div class="item-note">${esc(item.note)}</div>` : ''}
        </div>
        <button type="button" class="btn-quiet" data-note="${item.id}">메모</button>
      </li>
    `).join('');

    $('#items-list').querySelectorAll('[data-toggle]').forEach((cb) => {
      cb.onchange = async () => {
        await api(`/api/todos/${cb.dataset.toggle}`, {
          method: 'PATCH',
          body: JSON.stringify({ is_done: cb.checked }),
        });
        await refreshWorkspace();
      };
    });

    $('#items-list').querySelectorAll('[data-note]').forEach((btn) => {
      btn.onclick = async () => {
        const item = state.todos.find((x) => x.id === Number(btn.dataset.note));
        const next = prompt('검토 메모나 결정 근거를 적어 주세요', item?.note || '');
        if (next === null) return;
        await api(`/api/todos/${btn.dataset.note}`, {
          method: 'PATCH',
          body: JSON.stringify({ note: next }),
        });
        await refreshWorkspace();
      };
    });
  }

  function renderOxPane() {
    const sel = $('#ox-doc-select');
    sel.innerHTML = state.docs.map((d) =>
      `<option value="${d.id}" ${d.id === state.activeDocId ? 'selected' : ''}>${esc(d.title)} (대기 ${d.counts.ox_pending})</option>`
    ).join('');
    sel.onchange = () => {
      state.activeDocId = Number(sel.value);
      renderSidebarAndMobileDocs();
      renderOxPane();
    };

    const doc = state.docs.find((d) => d.id === state.activeDocId);
    const box = $('#ox-proposals-box');
    if (!doc || !doc.ox_proposals || !doc.ox_proposals.length) {
      box.innerHTML = '<div class="empty-guide">검토 대기 중인 수정안이 없습니다. 위에서 두뇌 모델을 고르고 검토 버튼을 누르면 수정안이 올라옵니다.</div>';
      return;
    }

    box.innerHTML = doc.ox_proposals.map((p) => `
      <div style="padding-top:16px;border-top:1px solid var(--line);">
        <div class="card-head">
          <div>
            <h2>${esc(p.doc_title)} · ${esc(p.agent_name)}</h2>
            <p class="mono">${esc(p.proposal_id)} · 승인(O) ${p.summary.approved_o} · 반려(X) ${p.summary.rejected_x} · 대기 ${p.summary.pending}${p.summary.git_ready ? ' · Git 반영 가능' : ''}</p>
          </div>
          ${p.summary.git_ready ? `<a class="btn-primary btn-link-outline" style="color:var(--accent-fg);background:var(--accent);border-color:var(--accent);" href="/api/docs/${doc.id}/export">반영본 .md 내려받기</a>` : ''}
        </div>
        ${p.items.map((it) => `
          <div class="ox-card" data-decision="${esc(it.decision)}">
            <div class="item-meta">
              <span class="mono">${esc(it.id)}</span>
              ${it.code ? `<span class="mono">${esc(it.code)}</span>` : ''}
              <span>${esc(it.section)}</span>
              <span class="tag ${it.decision === 'pending' ? 'pending' : ''}">${it.decision === 'approved' ? 'O 승인' : it.decision === 'rejected' ? 'X 반려' : '검토 대기'}</span>
            </div>
            <strong>${esc(it.summary)}</strong>
            <div class="ox-diff">
              <div class="diff-pane"><span class="diff-label">기존 원문</span>${esc(it.before_text || '(신규 추가 항목)')}</div>
              <div class="diff-pane"><span class="diff-label">제안된 수정안</span>${esc(it.after_text)}</div>
            </div>
            <p class="hint">O 승인 시: ${esc(it.if_approved)} · X 반려 시: ${esc(it.if_rejected)}</p>
            ${it.author_note ? `<div class="item-note">반려 메모: ${esc(it.author_note)}</div>` : ''}
            <div class="ox-actions">
              <button type="button" class="btn-primary" data-ox-act="approved" data-prop="${esc(p.proposal_id)}" data-item="${esc(it.id)}">O 승인</button>
              <button type="button" class="btn-danger" data-ox-act="rejected" data-prop="${esc(p.proposal_id)}" data-item="${esc(it.id)}">X 반려 및 메모</button>
            </div>
          </div>
        `).join('')}
      </div>
    `).join('');

    box.querySelectorAll('[data-ox-act]').forEach((btn) => {
      btn.onclick = async () => {
        const decision = btn.dataset.oxAct;
        let note = '';
        if (decision === 'rejected') {
          const input = prompt('반려 이유나 다음 검토에서 제외할 기준을 적어 주세요', '수치 기준을 마스터 표와 맞춘 뒤 다시 올릴 것');
          if (input === null) return;
          note = input;
        }
        await api('/api/ox/decide', {
          method: 'POST',
          body: JSON.stringify({
            doc_id: doc.id,
            proposal_id: btn.dataset.prop,
            item_id: btn.dataset.item,
            decision,
            author_note: note,
          }),
        });
        notify(decision === 'approved' ? 'O 승인 기록됨. 묶음 항목이 모두 승인되면 원문에 자동 반영됩니다.' : 'X 반려 메모가 저장되었습니다. 다음 두뇌 검토 시 재제안 금지 기준으로 전달됩니다.');
        await refreshWorkspace();
      };
    });
  }

  async function handleMarkdownFileUpload(file) {
    if (!file) return;
    const text = await file.text();
    try {
      const res = await api('/api/prd/import', {
        method: 'POST',
        body: JSON.stringify({
          text,
          file_name: file.name,
          package_id: state.selectedPackageId,
        }),
      });
      state.activeDocId = res.doc_id;
      notify(`${res.title} 불러오기 완료 (신규 ${res.added}개)`);
      await refreshWorkspace();
      switchNav('docs');
    } catch (err) {
      notify(err.message, true);
    }
  }

  // ── Remote Key Vault · Unified MCP Engine · Security Shield ──
  function isCurrentUserOwner() {
    return state.me?.role === 'owner' || Boolean(state.teamData?.is_owner);
  }

  async function refreshMcpControlPlane() {
    try {
      const ownerRole = state.me?.role === 'owner';
      const [mcp, team, keys, sec] = await Promise.all([
        api('/api/mcp/status'),
        api('/api/team/members'),
        ownerRole ? api('/api/brain/keys').catch(() => null) : Promise.resolve(null),
        ownerRole ? api('/api/security/status').catch(() => null) : Promise.resolve(null),
      ]);
      state.mcpStatus = mcp;
      state.teamData = team || { is_owner: ownerRole, members: [] };
      state.brainKeys = ownerRole ? keys : null;
      state.securityStatus = ownerRole ? sec : null;
      renderMcpPane();
    } catch (err) {
      notify(err.message, true);
    }
  }

  function renderProviderKeyCard(prefix, info) {
    const badge = $(`#${prefix}-key-badge`);
    const toggleBtn = $(`#${prefix}-key-toggle`);
    const deleteBtn = $(`#${prefix}-key-delete`);
    if (!badge || !toggleBtn || !deleteBtn || !info) return;

    // 오직 등록 / 미등록 / 확인불가 3상태만 표시하며 키 힌트는 일절 노출하지 않습니다.
    badge.textContent = info.status;
    badge.className = info.status === '등록'
      ? 'tag'
      : info.status === '확인불가'
      ? 'tag danger'
      : 'tag pending';

    if (info.can_disconnect) {
      toggleBtn.textContent = '연결 해제';
      toggleBtn.disabled = false;
      toggleBtn.dataset.nextEnabled = 'false';
    } else if (info.can_reconnect) {
      toggleBtn.textContent = '다시 연결';
      toggleBtn.disabled = false;
      toggleBtn.dataset.nextEnabled = 'true';
    } else {
      toggleBtn.textContent = '연결 해제';
      toggleBtn.disabled = true;
      toggleBtn.dataset.nextEnabled = 'false';
    }

    deleteBtn.disabled = !info.can_delete;
  }

  function renderMcpPane() {
    const isOwner = isCurrentUserOwner();

    // 팀원 계정에는 API 키 관리 블록, 일괄 차단 버튼, 침입 로그 블록을 완전히 숨깁니다.
    const ownerVaultBlock = $('#owner-key-vault-block');
    const ownerSecBlock = $('#owner-security-block');
    const revokeBtn = $('#revoke-mcp-tokens');
    const genLabel = $('#mcp-gen-label');

    if (ownerVaultBlock) ownerVaultBlock.hidden = !isOwner;
    if (ownerSecBlock) ownerSecBlock.hidden = !isOwner;
    if (revokeBtn) revokeBtn.hidden = !isOwner;
    if (genLabel) genLabel.hidden = !isOwner;

    if (isOwner && state.brainKeys) {
      renderProviderKeyCard('gem', state.brainKeys.gemini);
      renderProviderKeyCard('cld', state.brainKeys.claude);
      const bs = state.brainKeys.backend_session;
      if (bs) {
        const stEl = $('#vault-session-state');
        const polEl = $('#vault-storage-policy');
        if (stEl) {
          const remTxt = bs.state === 'active' && bs.remaining_secs > 0
            ? ` (남은 대기 전환 ${Math.ceil(bs.remaining_secs / 60)}분)`
            : '';
          stEl.textContent = `백엔드 세션: ${bs.state_label}${remTxt}`;
        }
        if (polEl) polEl.textContent = bs.storage_policy;
      }
    }

    if (isOwner && state.securityStatus) {
      const sec = state.securityStatus;
      const lockBtn = $('#toggle-lockdown-btn');
      const unbanBtn = $('#unban-ips-btn');
      const banSum = $('#banned-ip-summary');
      const incList = $('#security-incident-list');

      if (lockBtn) {
        lockBtn.textContent = sec.lockdown_engaged ? '폐쇄 잠금 해제' : '금고 긴급 잠금';
        lockBtn.className = sec.lockdown_engaged ? 'btn-primary' : '';
        lockBtn.dataset.engaged = sec.lockdown_engaged ? 'true' : 'false';
      }
      if (unbanBtn) {
        unbanBtn.hidden = sec.banned_ip_count === 0;
      }
      if (banSum) {
        banSum.textContent = sec.lockdown_engaged
          ? `금고 폐쇄 잠금 중 · 차단된 공격 IP ${sec.banned_ip_count}곳`
          : `차단된 공격 IP ${sec.banned_ip_count}곳`;
      }
      if (incList) {
        const items = sec.incidents || [];
        if (!items.length) {
          incList.innerHTML = '<li class="empty-guide">감지된 데이터 탈취·비인가 탐색 시도가 없습니다.</li>';
        } else {
          incList.innerHTML = items.slice(0, 12).map((inc) => `
            <li class="incident-row tier-${inc.tier}">
              <div class="incident-meta">
                <span class="tag ${inc.tier >= 2 ? 'danger' : 'pending'}">${inc.tier >= 2 ? '2단계 금고 폐쇄' : '1단계 IP 차단'}</span>
                <strong class="mono">${esc(inc.client_ip)}${inc.country ? ` (${esc(inc.country)})` : ''}</strong>
                <span class="mono">${esc(inc.method)} ${esc(inc.path)}</span>
                <span>${esc(inc.category)}</span>
                ${inc.actor_email ? `<span class="mono">계정: ${esc(inc.actor_email)}</span>` : ''}
                <span class="hint" style="margin:0;">${esc((inc.timestamp || '').replace('T', ' ').slice(0, 19))}</span>
              </div>
              <p class="incident-action">${esc(inc.action_taken)}</p>
            </li>
          `).join('');
        }
      }
    }

    const mcp = state.mcpStatus;
    if (mcp) {
      const epText = $('#mcp-endpoint-text');
      if (epText) {
        epText.textContent = mcp.endpoint_ready
          ? `/mcp 연결됨 · ${mcp.active_engine_title}`
          : '/mcp 점검 필요';
      }
      if (genLabel && isOwner) {
        genLabel.textContent = `활성 열쇠 세대 #${mcp.key_generation}`;
      }

      const engList = $('#mcp-engine-list');
      if (engList) {
        engList.innerHTML = (mcp.engines || []).map((eng) => `
          <div class="engine-card ${eng.active ? 'active' : ''}">
            <div class="engine-info">
              <div class="engine-title-row">
                <strong>${esc(eng.engine_title)}</strong>
                <span class="tag">${esc(eng.category_label)} · 양식 ${eng.templates_count}종</span>
              </div>
              <p class="engine-desc">${esc(eng.description)}</p>
            </div>
            ${eng.active
              ? `<span class="engine-status-pill"><span class="dot" aria-hidden="true"></span>${esc(eng.status_label)}</span>`
              : `<button type="button" data-apply-engine="${esc(eng.package_id)}">엔진 적용</button>`}
          </div>
        `).join('');

        engList.querySelectorAll('[data-apply-engine]').forEach((btn) => {
          btn.onclick = async () => {
            btn.disabled = true;
            try {
              const updated = await api('/api/mcp/engine', {
                method: 'POST',
                body: JSON.stringify({ package_id: btn.dataset.applyEngine }),
              });
              state.mcpStatus = updated;
              state.selectedPackageId = updated.active_package_id;
              renderPackageAndTemplates();
              renderMcpPane();
              notify(`${updated.active_engine_title}이 기본 MCP 엔진으로 적용되었습니다.`);
            } catch (err) {
              notify(err.message, true);
            } finally {
              btn.disabled = false;
            }
          };
        });
      }
    }

    const teamList = $('#team-member-list');
    const addForm = $('#add-team-form');
    const memberNote = $('#team-member-only-note');
    if (teamList && state.teamData) {
      if (addForm) addForm.hidden = !isOwner;
      if (memberNote) memberNote.hidden = isOwner;

      teamList.innerHTML = (state.teamData.members || []).map((m) => `
        <li class="team-row">
          <div class="team-row-meta">
            <strong class="mono">${esc(m.email)}</strong>
            <span class="tag ${m.role === 'owner' ? '' : 'pending'}">${m.role === 'owner' ? '오너' : '인증 팀원'}</span>
            ${m.is_self ? '<span class="hint" style="margin:0;">현재 로그인</span>' : ''}
          </div>
          ${isOwner && m.role !== 'owner'
            ? `<button type="button" class="btn-danger" data-revoke-member="${esc(m.email)}">접근 해제</button>`
            : ''}
        </li>
      `).join('');

      teamList.querySelectorAll('[data-revoke-member]').forEach((btn) => {
        btn.onclick = async () => {
          const targetEmail = btn.dataset.revokeMember;
          btn.disabled = true;
          try {
            await api(`/api/team/members/${encodeURIComponent(targetEmail)}`, { method: 'DELETE' });
            notify(`${targetEmail} 계정의 저장소 접근 권한이 즉시 해제되었습니다.`);
            await refreshMcpControlPlane();
          } catch (err) {
            notify(err.message, true);
            btn.disabled = false;
          }
        };
      });
    }
  }

  async function syncCatalogAfterKeyChange() {
    try {
      const fresh = await api('/api/brain/catalog?refresh=1');
      state.brainCatalog = fresh || DEFAULT_BRAIN_CATALOG;
      renderBrainSelectors();
    } catch (_) {}
  }

  async function init() {
    initTheme();
    await bootWasm();

    try {
      state.gate = await api('/api/auth/gate');
    } catch (_) {}
    applyAuthGateUI();

    $('#auth-form').onsubmit = async (e) => {
      e.preventDefault();
      try {
        $('#auth-err').textContent = '';
        const email = $('#email').value.trim();
        const password = $('#password').value;
        if (state.gate.setup_required) {
          const res = await api('/api/auth/signup', {
            method: 'POST',
            body: JSON.stringify({ email, password }),
          });
          if (res.email) {
            await enterApp(res);
            return;
          }
        }
        const me = await api('/api/auth/login', {
          method: 'POST',
          body: JSON.stringify({ email, password }),
        });
        await enterApp(me);
      } catch (err) {
        $('#auth-err').textContent = err.message;
      }
    };

    $('#signup-btn').onclick = async () => {
      try {
        $('#auth-err').textContent = '';
        const email = $('#email').value.trim();
        const password = $('#password').value;
        const res = await api('/api/auth/signup', {
          method: 'POST',
          body: JSON.stringify({ email, password }),
        });
        if (res.email) {
          await enterApp(res);
        } else {
          $('#auth-err').textContent = res.message || '인증 메일 확인 후 로그인해 주세요.';
        }
      } catch (err) {
        $('#auth-err').textContent = err.message;
      }
    };

    $('#logout-btn').onclick = async () => {
      await api('/api/auth/logout', { method: 'POST' });
      location.reload();
    };

    $$('[data-nav]').forEach((b) => {
      b.onclick = () => switchNav(b.dataset.nav);
    });

    $$('[data-subtab]').forEach((b) => {
      b.onclick = () => {
        state.activeSubtab = b.dataset.subtab;
        renderDocsPane();
      };
    });

    $$('[data-filter]').forEach((b) => {
      b.onclick = () => {
        state.filterKind = b.dataset.filter;
        $$('[data-filter]').forEach((x) => x.setAttribute('aria-pressed', x === b));
        renderDocsPane();
      };
    });

    $('#draft-md').addEventListener('input', updateLiveGauge);

    const rawModeBtn = $('#mode-raw-btn');
    const renModeBtn = $('#mode-render-btn');
    if (rawModeBtn && renModeBtn) {
      rawModeBtn.onclick = () => setEditorViewMode('raw');
      renModeBtn.onclick = () => setEditorViewMode('rendered');
    }

    const proseInput = $('#request-prose-input');
    if (proseInput) {
      proseInput.addEventListener('input', syncProseRowsStepFive);
      window.addEventListener('resize', syncProseRowsStepFive);
    }

    const newProjBtn = $('#new-project-btn');
    if (newProjBtn) {
      newProjBtn.onclick = async () => {
        const entered = prompt('새 기획서 프로젝트(게임·서비스·과제) 제목을 입력해 주세요', '');
        if (entered === null || !entered.trim()) return;
        newProjBtn.disabled = true;
        try {
          const res = await api('/api/projects', {
            method: 'POST',
            body: JSON.stringify({
              title: entered.trim(),
              package_id: state.selectedPackageId,
            }),
          });
          state.activeProjectAb = res.project.project_ab;
          state.activeRequestCode = res.request_sheet.code;
          await refreshWorkspace(false);
          $('#draft-md').value = '';
          if (state.templates.length) selectTemplate(state.templates[0].id, true);
          notify(`새 프로젝트 [${res.project.project_ab}] ${res.project.title} 및 첫 요청서(${res.request_sheet.file_name})가 준비되었습니다.`);
        } catch (err) {
          notify(err.message, true);
        } finally {
          newProjBtn.disabled = false;
        }
      };
    }

    const newNoteBtn = $('#new-request-note-btn');
    if (newNoteBtn) {
      newNoteBtn.onclick = async () => {
        newNoteBtn.disabled = true;
        try {
          const cd = state.selectedTemplate?.code || '00';
          const sheet = await api('/api/requests/new-note', {
            method: 'POST',
            body: JSON.stringify({
              project_ab: state.activeProjectAb,
              template_cd: cd,
            }),
          });
          state.activeRequestCode = sheet.code;
          await refreshWorkspace(false);
          $('#request-prose-input').focus();
          notify(`이전 요청서와 분리된 새 요청서(${sheet.file_name})가 추가되었습니다.`);
        } catch (err) {
          notify(err.message, true);
        } finally {
          newNoteBtn.disabled = false;
        }
      };
    }

    const tempSaveBtn = $('#temp-save-request-btn');
    if (tempSaveBtn) {
      tempSaveBtn.onclick = async () => {
        tempSaveBtn.disabled = true;
        try {
          const curSheet = currentActiveRequestSheet();
          const res = await api('/api/requests/draft', {
            method: 'POST',
            body: JSON.stringify({
              code: curSheet?.status === 'draft' ? curSheet.code : null,
              project_ab: state.activeProjectAb,
              project_title: $('#project-title-input')?.value?.trim() || null,
              package_id: state.selectedPackageId,
              template_cd: state.selectedTemplate?.code || '00',
              prose_md: $('#request-prose-input')?.value || '',
            }),
          });
          state.activeRequestCode = res.request_sheet.code;
          await refreshWorkspace(true);
          renderAuthoringRoom(true);
          notify(`요청서 임시저장 완료 (${res.request_sheet.file_name})`);
        } catch (err) {
          notify(err.message, true);
        } finally {
          tempSaveBtn.disabled = false;
        }
      };
    }

    const runRequestExecution = async (forceDirectReplace) => {
      const prose = ($('#request-prose-input')?.value || '').trim();
      if (!prose) {
        notify('작성방 대화창에 기획 의도나 보완 지시를 한 줄 이상 입력해 주세요.', true);
        return;
      }
      const execBtn = $('#execute-request-btn');
      const directBtn = $('#direct-replace-request-btn');
      if (execBtn) execBtn.disabled = true;
      if (directBtn) directBtn.disabled = true;
      try {
        const curSheet = currentActiveRequestSheet();
        const res = await api('/api/requests/execute', {
          method: 'POST',
          body: JSON.stringify({
            code: curSheet?.status === 'draft' ? curSheet.code : null,
            project_ab: state.activeProjectAb,
            project_title: $('#project-title-input')?.value?.trim() || null,
            package_id: state.selectedPackageId,
            template_cd: state.selectedTemplate?.code || '00',
            prose_md: prose,
            force_direct_replace: Boolean(forceDirectReplace),
            brain_profile: currentBrainPayload(),
          }),
        });
        state.activeRequestCode = res.request_sheet.code;
        if (res.primary_doc_id) state.activeDocId = res.primary_doc_id;
        await refreshWorkspace(false);

        const targetDoc = state.docs.find((d) => d.id === res.primary_doc_id);
        if (targetDoc) {
          $('#draft-md').value = targetDoc.clean_md || '';
          updateLiveGauge();
        }

        if (res.ox_proposals_created > 0) {
          notify(
            `요청서 ${res.request_sheet.code} 봉인 완료 · 기존 문서 보호를 위해 OX 수정안 ${res.ox_proposals_created}건을 올렸습니다. OX 수정안 검토 탭에서 O 승인 시 ${res.request_sheet.version_label} 버전으로 반영됩니다.`
          );
        } else {
          notify(
            `요청서 ${res.request_sheet.file_name} 봉인 및 기획서 ${res.direct_docs_written}종 초안 작성 완료 (${res.agent_used})`
          );
        }
      } catch (err) {
        notify(err.message, true);
      } finally {
        if (execBtn) execBtn.disabled = false;
        if (directBtn) directBtn.disabled = false;
      }
    };

    const execReqBtn = $('#execute-request-btn');
    if (execReqBtn) {
      execReqBtn.onclick = () => runRequestExecution(false);
    }
    const directReqBtn = $('#direct-replace-request-btn');
    if (directReqBtn) {
      directReqBtn.onclick = () => runRequestExecution(true);
    }

    const memForm = $('#memory-search-form');
    if (memForm) {
      memForm.onsubmit = async (e) => {
        e.preventDefault();
        const q = ($('#memory-query-input')?.value || '').trim();
        const onlyCur = $('#memory-project-only')?.checked;
        const box = $('#memory-search-results');
        const btn = $('#run-memory-search-btn');
        if (!box) return;
        if (btn) btn.disabled = true;
        try {
          const params = new URLSearchParams({
            q,
            rounds: '3',
            budget: '10000',
          });
          if (onlyCur && state.activeProjectAb) {
            params.set('project_ab', state.activeProjectAb);
          }
          const rep = await api(`/api/memory/search?${params.toString()}`);
          if (!rep.hits || !rep.hits.length) {
            box.innerHTML = `<div class="empty-guide">조건에 맞는 요청서 기억이 없습니다.${
              rep.unknown_terms?.length ? ` (기록 미등재 낱말: ${esc(rep.unknown_terms.join(', '))})` : ''
            }</div>`;
            return;
          }
          const unknownBanner = rep.unknown_terms?.length
            ? `<p class="hint">기록에 없는 낱말(추측 배제): <span class="mono">${esc(rep.unknown_terms.join(', '))}</span></p>`
            : '';
          box.innerHTML = `
            <div class="hint mono">1~${rep.rounds_executed}차 선별 완료 · 적중 ${rep.hits.length}건 · 복원 분량 ${rep.used_tokens.toLocaleString()} / ${rep.budget_tokens.toLocaleString()} 토큰</div>
            ${unknownBanner}
            ${rep.hits.map((h) => `
              <div class="memory-hit-card">
                <div class="memory-hit-meta">
                  <span class="tag">${h.round}차 포집</span>
                  <span class="mono">${esc(h.code)}</span>
                  <span class="mono">${esc(h.file_name)}</span>
                  <span>점수 ${h.score} · ${h.bundle_tokens.toLocaleString()} 토큰</span>
                </div>
                <div class="memory-hit-prose">${esc(h.request_prose_md)}</div>
                ${(h.linked_specs || []).map((ls) => `
                  <div class="memory-linked-excerpt">
                    <strong>[${esc(ls.template_cd)}] ${esc(ls.doc_title)} (${esc(ls.version_label)})</strong>\n${esc((ls.excerpt_md || '').slice(0, 420))}${(ls.excerpt_md || '').length > 420 ? '...' : ''}
                  </div>
                `).join('')}
                <div class="row-actions">
                  <button type="button" class="btn-quiet" data-mem-load-req="${esc(h.code)}" data-mem-ab="${esc(h.project_ab)}">이 요청서 열람</button>
                  ${(h.linked_specs || []).map((ls) =>
                    `<button type="button" class="linked-doc-pill" data-mem-open-doc="${ls.doc_id}">[${esc(ls.template_cd)}] 기획서 본문 열기</button>`
                  ).join('')}
                </div>
              </div>
            `).join('')}
          `;

          box.querySelectorAll('[data-mem-load-req]').forEach((b) => {
            b.onclick = () => {
              state.activeProjectAb = b.dataset.memAb || state.activeProjectAb;
              state.activeRequestCode = b.dataset.memLoadReq;
              renderAuthoringRoom(false);
            };
          });
          box.querySelectorAll('[data-mem-open-doc]').forEach((b) => {
            b.onclick = () => {
              const did = Number(b.dataset.memOpenDoc);
              const doc = state.docs.find((d) => d.id === did);
              if (!doc) return;
              state.activeDocId = doc.id;
              renderSidebarAndMobileDocs();
              const tpl = state.templates.find((t) => t.code === doc.template_cd);
              if (tpl) selectTemplate(tpl.id, true);
              $('#draft-md').value = doc.clean_md || '';
              updateLiveGauge();
            };
          });
        } catch (err) {
          notify(err.message, true);
        } finally {
          if (btn) btn.disabled = false;
        }
      };
    }

    $('#load-sample-pkg-btn').onclick = () => {
      $('#custom-pkg-json').value = state.samplePackageJson || '';
    };

    $('#upload-pkg-input').onchange = async (e) => {
      const f = e.target.files[0];
      if (!f) return;
      $('#custom-pkg-json').value = await f.text();
    };

    $('#install-pkg-btn').onclick = async () => {
      const raw = $('#custom-pkg-json').value.trim();
      if (!raw) {
        notify('패키지 JSON 내용을 입력하거나 예시 포맷 채우기를 눌러 주세요.', true);
        return;
      }
      try {
        const parsed = JSON.parse(raw);
        const installed = await api('/api/packages', {
          method: 'POST',
          body: JSON.stringify(parsed),
        });
        const pkgData = await api('/api/packages');
        state.packages = pkgData.packages || [];
        state.selectedPackageId = installed.id;
        renderPackageAndTemplates();
        await refreshMcpControlPlane();
        notify(`${installed.name} 패키지가 등록되어 통합 MCP 엔진 목록에도 추가되었습니다.`);
      } catch (err) {
        notify(`패키지 등록 실패: ${err.message}`, true);
      }
    };

    $('#insert-asset-btn').onclick = () => {
      const promptText = $('#asset-prompt-box').value.trim();
      if (!promptText) return;
      const ed = $('#draft-md');
      ed.value = `${ed.value.trimEnd()}\n\n## 에셋 생성 프롬프트 시트\n- [ ] AS-90 [P0] 투영 각도·재질 팔레트·투명 배경 일관성 확인\n\`\`\`text\n${promptText}\n\`\`\`\n`;
      updateLiveGauge();
      notify('에셋 프롬프트가 본문 아래에 추가되었습니다.');
    };

    $('#save-draft-btn').onclick = async () => {
      const btn = $('#save-draft-btn');
      btn.disabled = true;
      try {
      const md = $('#draft-md').value;
      const curProj = currentActiveProject();
      const curTpl = state.selectedTemplate;
      const res = await api('/api/prd/import', {
        method: 'POST',
        body: JSON.stringify({
          text: md,
          file_name: `${curProj ? curProj.project_ab : state.selectedPackageId}_${curTpl ? curTpl.code : 'draft'}.md`,
          package_id: state.selectedPackageId,
        }),
      });
        state.activeDocId = res.doc_id;
        notify(`${res.title} 저장 완료 (신규 ${res.added}개 · 갱신 ${res.updated}개)`);
        await refreshWorkspace();
        switchNav('docs');
      } catch (err) {
        notify(err.message, true);
      } finally {
        btn.disabled = false;
      }
    };

    $('#upload-md-input').onchange = (e) => handleMarkdownFileUpload(e.target.files[0]);
    $('#mobile-upload-md-input').onchange = (e) => handleMarkdownFileUpload(e.target.files[0]);

    $('#add-todo-form').onsubmit = async (e) => {
      e.preventDefault();
      if (!state.activeDocId) return;
      const input = $('#new-todo-title');
      if (!input.value.trim()) return;
      await api('/api/todos', {
        method: 'POST',
        body: JSON.stringify({
          doc_id: state.activeDocId,
          title: input.value.trim(),
          kind: $('#new-todo-kind').value,
        }),
      });
      input.value = '';
      await refreshWorkspace();
    };

    $('#run-cloud-ontology').onclick = async () => {
      if (!state.activeDocId) return;
      const btn = $('#run-cloud-ontology');
      const box = $('#ox-proposals-box');
      const payload = currentBrainPayload();
      btn.disabled = true;
      box.innerHTML = '<div class="skeleton-bar" style="width:62%;"></div><div class="skeleton-bar" style="width:88%;"></div><div class="skeleton-bar" style="width:74%;"></div>';
      try {
        const res = await api(`/api/ai/review/${state.activeDocId}`, {
          method: 'POST',
          body: JSON.stringify(payload),
        });
        notify(`검토 완료 (${res.agent_name} · 수정안 ${res.items.length}건 도착)`);
        await refreshWorkspace();
        renderOxPane();
      } catch (err) {
        notify(err.message, true);
        renderOxPane();
      } finally {
        btn.disabled = false;
      }
    };

    $('#run-local-cli-job').onclick = async () => {
      if (!state.activeDocId) return;
      try {
        const payload = currentBrainPayload();
        const job = await api(`/api/jobs/enqueue/${state.activeDocId}`, {
          method: 'POST',
          body: JSON.stringify(payload),
        });
        notify(`내 PC 워커 큐에 등록되었습니다 (${job.job_id} · ${payload.family}/${payload.model}/${payload.effort}).`);
      } catch (err) {
        notify(err.message, true);
      }
    };

    const refreshBtn = $('#refresh-brain-models');
    if (refreshBtn) {
      refreshBtn.onclick = async () => {
        refreshBtn.disabled = true;
        try {
          const fresh = await api('/api/brain/catalog?refresh=1');
          state.brainCatalog = fresh || DEFAULT_BRAIN_CATALOG;
          renderBrainSelectors();
          const live = (state.brainCatalog.server_status?.live_sources || []).join(', ');
          notify(live ? `실시간 API 모델 목록을 갱신했습니다 (${live}).` : '최신 모델 카탈로그(Gemini 4 원소 계열 · Claude 5.5/Fable 5.2)로 동기화했습니다.');
        } catch (err) {
          notify(err.message, true);
        } finally {
          refreshBtn.disabled = false;
        }
      };
    }

    const bindProviderKeyControls = (prefix, provider, labelKo) => {
      const saveBtn = $(`#${prefix}-key-save`);
      const toggleBtn = $(`#${prefix}-key-toggle`);
      const delBtn = $(`#${prefix}-key-delete`);
      const input = $(`#${prefix}-key-input`);

      if (saveBtn && input) {
        saveBtn.onclick = async () => {
          const val = input.value.trim();
          if (!val) {
            notify(`새 ${labelKo} API 키를 입력해 주세요.`, true);
            return;
          }
          saveBtn.disabled = true;
          try {
            state.brainKeys = await api('/api/brain/keys', {
              method: 'POST',
              body: JSON.stringify({ provider, api_key: val }),
            });
            input.value = '';
            renderMcpPane();
            await syncCatalogAfterKeyChange();
            notify(`${labelKo} API 키가 원격 암호화 금고로 전송되었으며 이 백엔드 디스크에는 남지 않습니다.`);
          } catch (err) {
            notify(err.message, true);
          } finally {
            saveBtn.disabled = false;
          }
        };
      }

      if (toggleBtn) {
        toggleBtn.onclick = async () => {
          const nextEnabled = toggleBtn.dataset.nextEnabled === 'true';
          toggleBtn.disabled = true;
          try {
            state.brainKeys = await api(`/api/brain/keys/${provider}`, {
              method: 'PATCH',
              body: JSON.stringify({ enabled: nextEnabled }),
            });
            renderMcpPane();
            await syncCatalogAfterKeyChange();
            notify(nextEnabled ? `${labelKo} API 키가 다시 연결되었습니다.` : `${labelKo} API 키 연결이 즉시 해제되었습니다.`);
          } catch (err) {
            notify(err.message, true);
          } finally {
            toggleBtn.disabled = false;
          }
        };
      }

      if (delBtn) {
        delBtn.onclick = async () => {
          delBtn.disabled = true;
          try {
            state.brainKeys = await api(`/api/brain/keys/${provider}`, { method: 'DELETE' });
            if (input) input.value = '';
            renderMcpPane();
            await syncCatalogAfterKeyChange();
            notify(`${labelKo} API 키가 원격 금고와 백엔드 메모리에서 삭제되었습니다.`);
          } catch (err) {
            notify(err.message, true);
          } finally {
            delBtn.disabled = false;
          }
        };
      }
    };

    bindProviderKeyControls('gem', 'gemini', 'Gemini');
    bindProviderKeyControls('cld', 'claude', 'Claude');

    $('#issue-mcp-token').onclick = async () => {
      const btn = $('#issue-mcp-token');
      btn.disabled = true;
      try {
        const res = await api('/api/mcp/token', { method: 'POST' });
        const origin = location.origin;
        $('#mcp-token-out').textContent = res.token;
        $('#mcp-cli-cmd').textContent =
`# 1) 원격 HTTP MCP 연결 등록 (캡차·브라우저 쿠키 없이 전용 열쇠로 연결)
claude mcp add --transport http forginator "${origin}/mcp" --header "Authorization: Bearer ${res.token}"

# 2) 내 PC가 켜져 있을 때 워커 실행 (웹에서 고른 Gemini/Claude 모델·강도 자동 적용)
forginator local-worker --server "${origin}" --token "${res.token}"`;
        $('#mcp-token-panel').hidden = false;
        notify(`전용 MCP 연결 열쇠가 발급되었습니다 (열쇠 세대 #${res.key_generation}).`);
      } catch (err) {
        notify(err.message, true);
      } finally {
        btn.disabled = false;
      }
    };

    const hideTokenBtn = $('#hide-mcp-token-panel');
    if (hideTokenBtn) {
      hideTokenBtn.onclick = () => {
        $('#mcp-token-panel').hidden = true;
        $('#mcp-token-out').textContent = '';
        $('#mcp-cli-cmd').textContent = '';
      };
    }

    const revokeMcpBtn = $('#revoke-mcp-tokens');
    if (revokeMcpBtn) {
      revokeMcpBtn.onclick = async () => {
        revokeMcpBtn.disabled = true;
        try {
          const res = await api('/api/mcp/revoke', { method: 'POST' });
          $('#mcp-token-panel').hidden = true;
          $('#mcp-token-out').textContent = '';
          $('#mcp-cli-cmd').textContent = '';
          await refreshMcpControlPlane();
          notify(`이전에 발급된 모든 MCP 연결 열쇠가 즉시 차단되었습니다 (새 열쇠 세대 #${res.key_generation}).`);
        } catch (err) {
          notify(err.message, true);
        } finally {
          revokeMcpBtn.disabled = false;
        }
      };
    }

    const purgeRamBtn = $('#purge-ram-btn');
    if (purgeRamBtn) {
      purgeRamBtn.onclick = async () => {
        purgeRamBtn.disabled = true;
        try {
          await api('/api/security/purge-ram', { method: 'POST' });
          await refreshMcpControlPlane();
          notify('백엔드 메모리에 적재된 세션 캐시를 즉시 비우고 비활성 대기 상태로 전환했습니다.');
        } catch (err) {
          notify(err.message, true);
        } finally {
          purgeRamBtn.disabled = false;
        }
      };
    }

    const shredAllBtn = $('#shred-all-keys-btn');
    if (shredAllBtn) {
      shredAllBtn.onclick = async () => {
        shredAllBtn.disabled = true;
        try {
          const res = await api('/api/security/shred-keys', { method: 'POST' });
          $('#mcp-token-panel').hidden = true;
          $('#mcp-token-out').textContent = '';
          $('#mcp-cli-cmd').textContent = '';
          await refreshMcpControlPlane();
          await syncCatalogAfterKeyChange();
          notify(`기존 API 키 전체가 원격 금고와 메모리에서 즉시 파기되었고 모든 MCP 연결 열쇠가 차단되었습니다 (새 세대 #${res.key_generation}).`);
        } catch (err) {
          notify(err.message, true);
        } finally {
          shredAllBtn.disabled = false;
        }
      };
    }

    const lockBtn = $('#toggle-lockdown-btn');
    if (lockBtn) {
      lockBtn.onclick = async () => {
        const currentlyEngaged = lockBtn.dataset.engaged === 'true';
        lockBtn.disabled = true;
        try {
          await api('/api/security/lockdown', {
            method: 'POST',
            body: JSON.stringify({ engage: !currentlyEngaged }),
          });
          await refreshMcpControlPlane();
          await syncCatalogAfterKeyChange();
          notify(!currentlyEngaged
            ? '원격 금고 연결이 긴급 폐쇄 잠금되었으며 백엔드 메모리가 즉시 비워졌습니다.'
            : '원격 금고 폐쇄 잠금이 해제되었습니다.');
        } catch (err) {
          notify(err.message, true);
        } finally {
          lockBtn.disabled = false;
        }
      };
    }

    const unbanBtn = $('#unban-ips-btn');
    if (unbanBtn) {
      unbanBtn.onclick = async () => {
        unbanBtn.disabled = true;
        try {
          await api('/api/security/unban-ips', { method: 'POST' });
          await refreshMcpControlPlane();
          notify('차단된 공격 IP 목록을 초기화했습니다.');
        } catch (err) {
          notify(err.message, true);
        } finally {
          unbanBtn.disabled = false;
        }
      };
    }

    const teamForm = $('#add-team-form');
    if (teamForm) {
      teamForm.onsubmit = async (e) => {
        e.preventDefault();
        const emailInput = $('#team-email');
        const pwInput = $('#team-password');
        const email = emailInput.value.trim();
        const password = pwInput.value;
        if (!email || password.length < 8) {
          notify('팀원 이메일과 8자 이상의 초기 비밀번호를 입력해 주세요.', true);
          return;
        }
        try {
          const added = await api('/api/team/members', {
            method: 'POST',
            body: JSON.stringify({ email, password }),
          });
          emailInput.value = '';
          pwInput.value = '';
          await refreshMcpControlPlane();
          notify(`인증 팀원(${added.email})이 추가되었습니다. 이제 같은 기획서 저장소에 로그인할 수 있습니다.`);
        } catch (err) {
          notify(err.message, true);
        }
      };
    }

    try {
      const me = await api('/api/auth/me');
      await enterApp(me);
    } catch (_) {
      $('#auth-shell').hidden = false;
      $('#app-shell').hidden = true;
      $('#mobile-bottom-nav').hidden = true;
    }
  }

  async function enterApp(me) {
    state.me = me;
    $('#auth-shell').hidden = true;
    $('#app-shell').hidden = false;
    $('#mobile-bottom-nav').hidden = false;
    $('#user-badge').hidden = false;
    $('#logout-btn').hidden = false;
    $('#vault-lock-badge').hidden = !me.closed_vault_locked;
    $('#user-email').textContent = me.email;

    const [meta, brainCat] = await Promise.all([
      api('/api/templates'),
      api('/api/brain/catalog').catch(() => DEFAULT_BRAIN_CATALOG),
    ]);
    state.packages = meta.packages || [];
    state.samplePackageJson = meta.sample_package_json || '';
    state.brainCatalog = brainCat || DEFAULT_BRAIN_CATALOG;

    await Promise.all([refreshWorkspace(), refreshMcpControlPlane()]);
    renderPackageAndTemplates();
    renderBrainSelectors();
    renderAuthoringRoom(false);
  }

  document.addEventListener('DOMContentLoaded', init);
})();
