// Forginator v0.3.0 Pure Rust WASM Host Bridge + Package & Dual-Brain Controller
// /humanizer + /unslop + /ui-ux-pro-max-skill (0 emojis, 0 exclamation marks, mobile 4-tab dock)
(() => {
  const $ = (sel) => document.querySelector(sel);
  const $$ = (sel) => [...document.querySelectorAll(sel)];
  const enc = new TextEncoder();
  const dec = new TextDecoder();

  const DEFAULT_BRAIN_CATALOG = {
    server_status: {
      gemini_cli_installed: false,
      gemini_api_configured: false,
      claude_cli_installed: false,
      claude_api_configured: false,
    },
    families: [
      {
        id: 'gemini',
        label: 'Gemini (Gemini CLI · API)',
        models: [
          { id: 'gemini-3.1-pro-preview', label: 'Gemini 3.1 Pro (심층 구조 · 교차 검증)' },
          { id: 'gemini-3-flash-preview', label: 'Gemini 3 Flash (빠른 표준 검토)' },
          { id: 'gemini-2.5-pro', label: 'Gemini 2.5 Pro (장문 정밀 검토)' },
          { id: 'gemini-2.5-flash', label: 'Gemini 2.5 Flash (초안 경량 점검)' },
        ],
        efforts: [
          { id: 'low', label: 'Low (경량 · 빠른 응답)' },
          { id: 'middle', label: 'Middle (표준 · 균형 추론)' },
          { id: 'high', label: 'High (심층 · 다단계 정밀 검증)' },
        ],
      },
      {
        id: 'claude',
        label: 'Claude (Claude CLI · API)',
        models: [
          { id: 'claude-opus-4-6', label: 'Claude Opus 4.6 (최상위 심층 설계 · opus)' },
          { id: 'claude-sonnet-4-6', label: 'Claude Sonnet 4.6 (표준 균형 검토 · sonnet)' },
          { id: 'opusplan', label: 'Claude OpusPlan (CLI 아키텍처 설계 · opusplan)' },
          { id: 'claude-haiku-4-5', label: 'Claude Haiku 4.5 (빠른 규칙·문장 점검 · haiku)' },
        ],
        efforts: [
          { id: 'low', label: 'Low (경량 · --effort low)' },
          { id: 'middle', label: 'Middle (표준 · --effort medium)' },
          { id: 'high', label: 'High (심층 · --effort high)' },
          { id: 'extreme', label: 'Extreme (초심층 · --effort xhigh / ultrathink)' },
          { id: 'max', label: 'Max (최대 한계 추론 · --effort max / 32k)' },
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
    brainChoice: {
      family: localStorage.getItem('forgi-brain-family') || 'claude',
      geminiModel: localStorage.getItem('forgi-model-gemini') || 'gemini-3.1-pro-preview',
      claudeModel: localStorage.getItem('forgi-model-claude') || 'claude-sonnet-4-6',
      geminiEffort: localStorage.getItem('forgi-effort-gemini') || 'high',
      claudeEffort: localStorage.getItem('forgi-effort-claude') || 'high',
    },
    docs: [],
    todos: [],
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
    const res = await fetch(path, Object.assign({}, opts, { headers }));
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
      `<option value="${esc(t.id)}">${esc(t.name.replace(/^\d+\.\s*/, ''))} (${esc(t.target_tokens)})</option>`
    ).join('');
    sel.onchange = () => {
      $('#draft-md').value = '';
      selectTemplate(sel.value);
    };
    if (state.templates.length) selectTemplate(state.templates[0].id);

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

  function selectTemplate(tid) {
    const t = state.templates.find((x) => x.id === tid);
    if (!t) return;
    state.selectedTemplate = t;
    const pkg = state.packages.find((p) => p.id === state.selectedPackageId);
    const pkgTag = pkg ? `[${pkg.category_label}] ` : '';
    $('#tpl-summary').textContent = `${pkgTag}${t.role} · ${t.summary}`;

    const container = $('#tpl-fields');
    container.innerHTML = t.fields.map((f, idx) => `
      <div class="section-card">
        <h3>${esc(f.heading)}</h3>
        <p class="hint">${esc(f.prompt_hint)}</p>
        <div class="chip-list">
          ${f.autocomplete.map((ac, k) =>
            `<button type="button" class="chip-btn" data-ac="${idx}:${k}">+ ${esc(ac.slice(0, 52))}${ac.length > 52 ? '...' : ''}</button>`
          ).join('')}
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

    if (!$('#draft-md').value.trim()) {
      const skeleton = `# ${t.name.replace(/^\d+\.\s*/, '')} 초안\n\n` +
        t.fields.map((f) => `## ${f.heading}\n${f.autocomplete[0] || '- [ ] 요구사항을 입력합니다'}\n`).join('\n');
      $('#draft-md').value = skeleton;
    }
    updateLiveGauge();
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
        localStorage.setItem('forgi-model-gemini', modSel.value);
      } else {
        state.brainChoice.claudeModel = modSel.value;
        localStorage.setItem('forgi-model-claude', modSel.value);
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
      family: $('#brain-family')?.value || 'claude',
      model: $('#brain-model')?.value || 'claude-sonnet-4-6',
      effort: $('#brain-effort')?.value || 'high',
    };
  }

  function updateBrainPreviewStrip() {
    const p = currentBrainPayload();
    const st = state.brainCatalog.server_status || {};
    let cliPreview = '';
    let readiness = '';

    if (p.family === 'gemini') {
      cliPreview = `gemini --model ${p.model} -p (강도: ${p.effort})`;
      const ready = st.gemini_cli_installed || st.gemini_api_configured;
      readiness = ready
        ? '서버 Gemini 두뇌 연결됨 (키 외부 비노출)'
        : '서버 Gemini 키 미등록 · 실행 시 내장 기준표로 먼저 검토합니다';
    } else {
      const cliAlias = p.model === 'claude-opus-4-6' ? 'opus'
        : p.model === 'claude-haiku-4-5' ? 'haiku'
        : p.model === 'opusplan' ? 'opusplan'
        : 'sonnet';
      const cliEff = p.effort === 'extreme' ? 'xhigh (ultrathink)'
        : p.effort === 'middle' ? 'medium'
        : p.effort;
      cliPreview = `claude -p --model ${cliAlias} --effort ${cliEff}`;
      const ready = st.claude_cli_installed || st.claude_api_configured;
      readiness = ready
        ? '서버 Claude 두뇌 연결됨 (키 외부 비노출)'
        : '서버 Claude 키 미등록 · 실행 시 내장 기준표로 먼저 검토합니다';
    }

    $('#brain-server-readiness').textContent = readiness;
    $('#brain-cli-preview').textContent = cliPreview;
  }

  // ── Workspace & Document Rendering ────────────────────────────
  async function refreshWorkspace() {
    const data = await api('/api/workspace');
    state.docs = data.docs || [];
    state.todos = data.todos || [];
    if (!state.activeDocId && state.docs.length) {
      state.activeDocId = state.docs[0].id;
    } else if (state.activeDocId && !state.docs.some((d) => d.id === state.activeDocId)) {
      state.activeDocId = state.docs.length ? state.docs[0].id : null;
    }
    renderSidebarAndMobileDocs();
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
    $('#subtab-source').hidden = state.activeSubtab !== 'source';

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
        notify(`${installed.name} 패키지가 등록되어 즉시 전환되었습니다.`);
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
        const res = await api('/api/prd/import', {
          method: 'POST',
          body: JSON.stringify({
            text: md,
            file_name: `${state.selectedPackageId}_draft.md`,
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

    $('#issue-mcp-token').onclick = async () => {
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
      } catch (err) {
        notify(err.message, true);
      }
    };

    $('#test-mcp-tool-btn').onclick = async () => {
      const toolName = $('#mcp-tool-select').value;
      const args = toolName === 'spec_read_concept' || toolName === 'spec_export_git_ready'
        ? { doc_id: state.activeDocId || 1 }
        : toolName === 'ontology_get_mindset'
        ? { package_id: state.selectedPackageId }
        : {};
      try {
        const rpc = await api('/mcp', {
          method: 'POST',
          body: JSON.stringify({
            jsonrpc: '2.0',
            id: 1,
            method: 'tools/call',
            params: { name: toolName, arguments: args },
          }),
        });
        $('#mcp-console-out').textContent = rpc?.result?.content?.[0]?.text || JSON.stringify(rpc, null, 2);
      } catch (err) {
        $('#mcp-console-out').textContent = err.message;
      }
    };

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

    renderPackageAndTemplates();
    renderBrainSelectors();
    await refreshWorkspace();
  }

  document.addEventListener('DOMContentLoaded', init);
})();
