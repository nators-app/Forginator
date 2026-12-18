// Forginator v1 Pure Rust WASM Host Bridge + Workbench Controller
// Follows /ui-taste (Density 7, Variance 3, Motion 2, 5 UI states, 0 exclamation marks, 0 emojis)
(() => {
  const $ = (sel) => document.querySelector(sel);
  const $$ = (sel) => [...document.querySelectorAll(sel)];
  const enc = new TextEncoder();
  const dec = new TextDecoder();

  let wasm = null;
  let state = {
    me: null,
    templates: [],
    assetPresets: [],
    selectedTemplate: null,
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
      $('#wasm-status').textContent = 'SSR 모드';
    }
  }

  function analyzeWithWasm(md) {
    if (!wasm) {
      const approx = md.length;
      return {
        tokens: approx,
        band_key: approx < 4000 ? 'under' : approx <= 10000 ? 'optimal' : 'over',
        band_label: approx < 4000 ? '초안 확장 구간 (4,000토큰 미만)' : '권장 심층 기획 구간 (4,000 ~ 10,000토큰)',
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

  function renderTemplateSelector() {
    const sel = $('#tpl-select');
    sel.innerHTML = state.templates.map((t) =>
      `<option value="${esc(t.id)}">${esc(t.name.replace(/^\d+\.\s*/, ''))} (${esc(t.target_tokens)})</option>`
    ).join('');
    sel.onchange = () => selectTemplate(sel.value);
    if (state.templates.length) selectTemplate(state.templates[0].id);

    const psel = $('#asset-preset-select');
    psel.innerHTML = state.assetPresets.map((p) =>
      `<option value="${esc(p.id)}">${esc(p.category)}</option>`
    ).join('');
    psel.onchange = () => applyAssetPreset(psel.value);
    if (state.assetPresets.length) applyAssetPreset(state.assetPresets[0].id);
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
    $('#tpl-summary').textContent = `${t.role} · ${t.summary}`;

    const container = $('#tpl-fields');
    container.innerHTML = t.fields.map((f, idx) => `
      <div class="section-card">
        <h3>${esc(f.heading)}</h3>
        <p class="hint">${esc(f.prompt_hint)}</p>
        <div class="chip-list">
          ${f.autocomplete.map((ac, k) =>
            `<button type="button" class="chip-btn" data-ac="${idx}:${k}">+ ${esc(ac.slice(0, 54))}${ac.length > 54 ? '...' : ''}</button>`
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

  async function refreshWorkspace() {
    const data = await api('/api/workspace');
    state.docs = data.docs || [];
    state.todos = data.todos || [];
    if (!state.activeDocId && state.docs.length) {
      state.activeDocId = state.docs[0].id;
    }
    renderSidebarDocs();
    if (state.activeNav === 'docs') renderDocsPane();
    if (state.activeNav === 'ox') renderOxPane();
  }

  function renderSidebarDocs() {
    const list = $('#doc-nav-list');
    if (!state.docs.length) {
      list.innerHTML = '<p class="hint" style="padding:4px 8px;">양식 집필에서 첫 기획서를 저장하면 폴더가 생깁니다</p>';
      return;
    }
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
        renderSidebarDocs();
        switchNav('docs');
      };
    });

    const totalOx = state.docs.reduce((acc, d) => acc + (d.counts.ox_pending || 0), 0);
    $('#nav-ox-badge').textContent = totalOx > 0 ? `${totalOx}` : '';
  }

  function renderDocsPane() {
    const doc = state.docs.find((d) => d.id === state.activeDocId);
    if (!doc) {
      $('#active-doc-title').textContent = '선택된 기획 문서 없음';
      $('#active-doc-meta').textContent = '왼쪽 양식 집필 탭에서 초안을 저장하거나 .md 파일을 올리면 항목이 정리됩니다';
      $('#items-list').innerHTML = '';
      return;
    }
    $('#active-doc-title').textContent = doc.title;
    $('#active-doc-meta').textContent =
      `약 ${doc.counts.tokens.toLocaleString()} 토큰 · 검토 ${doc.counts.review} · 미결 ${doc.counts.pending_open} · OX 대기 ${doc.counts.ox_pending}`;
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
      $('#items-list').innerHTML = '<li class="empty-guide">조건에 맞는 항목이 없습니다. 위 입력창에서 검토 또는 미결 항목을 추가할 수 있습니다.</li>';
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
        <button type="button" class="btn-quiet" data-note="${item.id}">주석</button>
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
        const next = prompt('검토 주석 또는 결정 근거를 적어 주세요', item?.note || '');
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
      renderOxPane();
    };

    const doc = state.docs.find((d) => d.id === state.activeDocId);
    const box = $('#ox-proposals-box');
    if (!doc || !doc.ox_proposals || !doc.ox_proposals.length) {
      box.innerHTML = '<div class="empty-guide">대기 중인 OX 보완 안건이 없습니다. 상단 검토 실행 버튼을 누르면 온톨로지 기준 보완안이 올라옵니다.</div>';
      return;
    }

    box.innerHTML = doc.ox_proposals.map((p) => `
      <div style="padding-top:16px;border-top:1px solid var(--line);">
        <div class="card-head">
          <div>
            <h2>${esc(p.doc_title)} · ${esc(p.agent_name)}</h2>
            <p class="mono">${esc(p.proposal_id)} · 승인(O) ${p.summary.approved_o} · 반려(X) ${p.summary.rejected_x} · 대기 ${p.summary.pending}${p.summary.git_ready ? ' · Git 반영 가능' : ''}</p>
          </div>
          ${p.summary.git_ready ? `<a class="btn-primary" style="text-decoration:none;display:inline-flex;align-items:center;padding:8px 16px;border-radius:8px;" href="/api/docs/${doc.id}/export">승인본 md 내려받기</a>` : ''}
        </div>
        ${p.items.map((it) => `
          <div class="ox-card" data-decision="${esc(it.decision)}">
            <div class="item-meta">
              <span class="mono">${esc(it.id)}</span>
              ${it.code ? `<span class="mono">${esc(it.code)}</span>` : ''}
              <span>${esc(it.section)}</span>
              <span class="tag ${it.decision === 'pending' ? 'pending' : ''}">${it.decision === 'approved' ? 'O 승인' : it.decision === 'rejected' ? 'X 반려' : '결재 대기'}</span>
            </div>
            <strong>${esc(it.summary)}</strong>
            <div class="ox-diff">
              <div class="diff-pane"><span class="diff-label">기존 원문</span>${esc(it.before_text || '(신규 추가 항목)')}</div>
              <div class="diff-pane"><span class="diff-label">온톨로지 보완안</span>${esc(it.after_text)}</div>
            </div>
            <p class="hint">승인 시: ${esc(it.if_approved)} · 반려 시: ${esc(it.if_rejected)}</p>
            ${it.author_note ? `<div class="item-note">작가의 말: ${esc(it.author_note)}</div>` : ''}
            <div class="row-actions" style="margin-top:12px;">
              <button type="button" class="btn-primary" data-ox-act="approved" data-prop="${esc(p.proposal_id)}" data-item="${esc(it.id)}">O 승인</button>
              <button type="button" class="btn-danger" data-ox-act="rejected" data-prop="${esc(p.proposal_id)}" data-item="${esc(it.id)}">X 반려 및 지시</button>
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
          const input = prompt('반려 사유 또는 재작성 지시(작가의 말)를 적어 주세요', '수치 근거를 마스터 표와 맞춘 뒤 다시 상정할 것');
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
        notify(decision === 'approved' ? 'O 승인 기록됨. 묶음 전 항목 승인 시 원문에 반영됩니다.' : 'X 반려 및 작가의 말이 저장되었습니다.');
        await refreshWorkspace();
      };
    });
  }

  async function init() {
    initTheme();
    await bootWasm();

    $('#auth-form').onsubmit = async (e) => {
      e.preventDefault();
      try {
        $('#auth-err').textContent = '';
        const email = $('#email').value.trim();
        const password = $('#password').value;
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

    $('#insert-asset-btn').onclick = () => {
      const promptText = $('#asset-prompt-box').value.trim();
      if (!promptText) return;
      const ed = $('#draft-md');
      ed.value = `${ed.value.trimEnd()}\n\n## 에셋 생성 프롬프트 시트\n- [ ] AS-90 [P0] 투영법·팔레트·RGBA 알파 배경 일관성 검수\n\`\`\`text\n${promptText}\n\`\`\`\n`;
      updateLiveGauge();
      notify('에셋 프롬프트 시트가 초안 하단에 추가되었습니다.');
    };

    $('#save-draft-btn').onclick = async () => {
      const btn = $('#save-draft-btn');
      btn.disabled = true;
      try {
        const md = $('#draft-md').value;
        const res = await api('/api/prd/import', {
          method: 'POST',
          body: JSON.stringify({ text: md, file_name: 'forginator_draft.md' }),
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

    $('#upload-md-input').onchange = async (e) => {
      const file = e.target.files[0];
      if (!file) return;
      const text = await file.text();
      try {
        const res = await api('/api/prd/import', {
          method: 'POST',
          body: JSON.stringify({ text, file_name: file.name }),
        });
        state.activeDocId = res.doc_id;
        notify(`${res.title} 병합 완료 (신규 ${res.added}개)`);
        await refreshWorkspace();
        switchNav('docs');
      } catch (err) {
        notify(err.message, true);
      }
    };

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
      btn.disabled = true;
      box.innerHTML = '<div class="skeleton-bar" style="width:62%;"></div><div class="skeleton-bar" style="width:88%;"></div><div class="skeleton-bar" style="width:74%;"></div>';
      try {
        const epKey = ($('#ephemeral-api-key')?.value || '').trim();
        const epProv = $('#ephemeral-provider')?.value || 'gemini';
        const headers = epKey ? { 'X-Ephemeral-Provider': epProv, 'X-Ephemeral-Api-Key': epKey } : {};
        const res = await api(`/api/ai/review/${state.activeDocId}`, { method: 'POST', headers });
        if ($('#ephemeral-api-key')) $('#ephemeral-api-key').value = '';
        notify(`온톨로지 검토 완료 (${res.agent_name} · 안건 ${res.items.length}건 상정)`);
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
        const job = await api(`/api/jobs/enqueue/${state.activeDocId}`, { method: 'POST' });
        notify(`로컬 PC CLI 작업 큐 등록 완료 (${job.job_id}). 켜져 있는 PC 워커가 수신해 실행합니다.`);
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
`# 1) 원격 HTTP MCP 등록 (폰·외부·클로드 코드·안티그래비티 캡차 없이 직결)
claude mcp add --transport http forginator "${origin}/mcp" --header "Authorization: Bearer ${res.token}"

# 2) 내 PC가 켜져 있을 때 로컬 CLI 워커 실행 (공유기 포트 개방 불필요)
forginator local-worker --server "${origin}" --token "${res.token}" --cli "claude -p"`;
        $('#mcp-token-panel').hidden = false;
      } catch (err) {
        notify(err.message, true);
      }
    };

    $('#test-mcp-tool-btn').onclick = async () => {
      const toolName = $('#mcp-tool-select').value;
      const args = toolName === 'spec_read_concept' || toolName === 'spec_export_git_ready'
        ? { doc_id: state.activeDocId || 1 }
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
    }
  }

  async function enterApp(me) {
    state.me = me;
    $('#auth-shell').hidden = true;
    $('#app-shell').hidden = false;
    $('#user-badge').hidden = false;
    $('#logout-btn').hidden = false;
    $('#user-email').textContent = me.email;

    const meta = await api('/api/templates');
    state.templates = meta.templates || [];
    state.assetPresets = meta.asset_presets || [];
    renderTemplateSelector();
    await refreshWorkspace();
  }

  document.addEventListener('DOMContentLoaded', init);
})();
