<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { fly } from 'svelte/transition';
  import { listen } from '@tauri-apps/api/event';

  import { api, errorText, type UiError } from './lib/api';
  import { refreshAll, online } from './lib/refresh.svelte.js';
  import { translate, type Lang } from './lib/i18n';
  import type { ConfigPatch, InstanceView, PermissionReport, Snapshot, OnboardingView } from './lib/types';
  import { shortPath } from './lib/format';

  import InstanceRow from './lib/InstanceRow.svelte';
  import DetailsPane from './lib/DetailsPane.svelte';
  import InstanceDialog from './lib/InstanceDialog.svelte';
  import DeleteDialog from './lib/DeleteDialog.svelte';
  import VersionView from './lib/VersionView.svelte';
  import SettingsView from './lib/SettingsView.svelte';
  import OnboardingPanel from './lib/OnboardingPanel.svelte';
  import Icon from './lib/Icon.svelte';
  import brandUrl from './assets/brand.png';
  import brandLightUrl from './assets/brand-light.png';
  import Modal from './lib/Modal.svelte';

  type View = 'launch' | 'versions' | 'settings';

  type Dialog =
    | { kind: 'new'; presetHome?: string; presetId?: string }
    | { kind: 'edit'; id: string }
    | { kind: 'delete'; id: string }
    | { kind: 'forceStop'; id: string; pid?: number };

  let view = $state<View>('launch');

  let snapshot = $state<Snapshot | null>(null);
  let selectedId = $state<string | null>(null);
  let lang = $state<Lang>('zh');
  let dialog = $state<Dialog | null>(null);
  let toast = $state<{ text: string; kind: 'ok' | 'err' } | null>(null);
  let showArchived = $state(false);
  let now = $state(Date.now());
  let loadError = $state<string | null>(null);
  let booting = $state(true);
  let permission = $state<PermissionReport | null>(null);
  /** 正在重启的实例 id：重启期间显示提示条，实例起来后自动清除 */
  let restartingId = $state<string | null>(null);
  /** 初始化向导（首次使用或从设置页手动重开时非空） */
  let onboarding = $state<OnboardingView | null>(null);
  /** 使用提示：单行轮播，每条 30s，可手动「下一个」，不可关闭（?noticeMs= 仅供调试） */
  const NOTICES = [
    'notice.restartLimit',
    'notice.homeSwitch',
    'notice.dshNextOnly',
    'notice.signing.sha256',
    'notice.signing.smartScreen'
  ] as const;
  /** 在线状态自动刷新间隔：10 分钟 */
  const ONLINE_REFRESH_MS = 10 * 60 * 1000;
  const NOTICE_MS =
    Number(new URLSearchParams(location.search).get('noticeMs')) || 30_000;
  /** 启动时从随机一条开始轮播（固定从第 0 条开始，用户永远只看得到前几条） */
  let noticeIndex = $state(Math.floor(Math.random() * NOTICES.length));
  /** 当前运行在安全模式的实例（取第一个用于提示条） */
  const safeModeView = $derived(
    snapshot?.instances.find((v) => v.running?.safeMode) ?? null
  );

  let pollTimer: ReturnType<typeof setInterval> | undefined;
  /** 在线状态（版本目录 + 更新检查）每 10 分钟刷新一次 */
  let onlineTimer: ReturnType<typeof setInterval> | undefined;
  let tickTimer: ReturnType<typeof setInterval> | undefined;
  let toastTimer: ReturnType<typeof setTimeout> | undefined;
  let noticeTimer: ReturnType<typeof setInterval> | undefined;
  let unlisten: (() => void) | undefined;

  const t = (key: string, vars?: Record<string, string | number>) => translate(lang, key, vars);

  function normPath(p: string): string {
    return p.replace(/\//g, '\\').replace(/\\+$/, '').toLowerCase();
  }

  function sameHome(a?: string, b?: string): boolean {
    if (!a || !b) return false;
    return normPath(a) === normPath(b);
  }

  function notify(text: string, kind: 'ok' | 'err' = 'ok') {
    toast = { text, kind };
    if (toastTimer) clearTimeout(toastTimer);
    if (noticeTimer) clearInterval(noticeTimer);
    toastTimer = setTimeout(() => (toast = null), kind === 'err' ? 6000 : 2600);
  }

  async function refresh() {
    try {
      const next = await api.snapshot();
      void api
        .permissionReport()
        .then((p) => (permission = p))
        .catch(() => (permission = null));
      snapshot = next;
      loadError = null;
      if (!selectedId || !next.instances.some((v) => v.instance.id === selectedId)) {
        const first = next.instances.find((v) => !v.instance.archived) ?? next.instances[0];
        selectedId = first?.instance.id ?? null;
      }
    } catch (err) {
      loadError = errorText(err as UiError);
    } finally {
      booting = false;
    }
  }

  /** 向导打开时的刷新：同时把它的 versions 拉新。
   *  否则刚导入的版本不会出现在面板下拉里，看起来像「导入没生效」。 */
  async function refreshOnboarding() {
    await refresh();
    if (!onboarding) return;
    try {
      onboarding = await api.onboardingState();
    } catch {
      /* 取不到就沿用旧数据，不打断用户 */
    }
  }

  async function guarded(action: () => Promise<void>) {
    try {
      await action();
      await refresh();
    } catch (err) {
      notify(errorText(err as UiError), 'err');
    }
  }

  /** 切到下一条提示；手动切换会重置轮播计时，保证新的一条也能完整停留 */
  function advanceNotice() {
    noticeIndex = (noticeIndex + 1) % NOTICES.length;
    if (noticeTimer) {
      clearInterval(noticeTimer);
      noticeTimer = setInterval(advanceNotice, NOTICE_MS);
    }
  }

    onMount(async () => {
    const stored = localStorage.getItem('dshla.lang');
    if (stored === 'en' || stored === 'zh') {
      lang = stored;
    } else {
      // 首次启动：跟随系统语言（不再固定中文）
      const sys = (navigator.language || '').toLowerCase();
      lang = sys.startsWith('zh') ? 'zh' : 'en';
    }
    await refresh();
    // 首次使用：从未完成/跳过向导时自动展开（设计见 docs/design-onboarding.md）
    try {
      const ob = await api.onboardingState();
      if (ob.autoOpen) onboarding = ob;
    } catch {
      /* 取不到就不打扰用户 */
    }
    if (location.hash === '#settings') view = 'settings';
    else if (location.hash === '#versions') view = 'versions';
    else if (location.hash === '#launch') view = 'launch';
    pollTimer = setInterval(refresh, 2000);
    noticeTimer = setInterval(advanceNotice, NOTICE_MS);
    // 启动拉一次（版本目录 + 更新检查一起），之后每 10 分钟一次；其余时候只有手动「刷新」
    void refreshAll();
    onlineTimer = setInterval(() => void refreshAll(true), ONLINE_REFRESH_MS);
    tickTimer = setInterval(() => (now = Date.now()), 1000);
    try {
      unlisten = await listen('launch:progress', () => {
        void refresh();
      });
    } catch {
      /* 浏览器预览时没有 Tauri 事件，忽略 */
    }
  });

  onDestroy(() => {
    if (pollTimer) clearInterval(pollTimer);
    if (onlineTimer) clearInterval(onlineTimer);
    if (tickTimer) clearInterval(tickTimer);
    if (toastTimer) clearTimeout(toastTimer);
    unlisten?.();
  });

  /**
   * 主题：`system` 交给 CSS 的 `prefers-color-scheme`（tokens.css 里已有该分支），
   * `light` / `dark` 用 `data-theme` 显式覆盖。空值等同 system。
   */
  function applyTheme(value: string | undefined) {
    const el = document.documentElement;
    const theme = (value ?? '').trim().toLowerCase();
    if (theme === 'light' || theme === 'dark') el.dataset.theme = theme;
    else delete el.dataset.theme;
  }

  /** 实际生效的明暗（`system` 时看系统），用于换图标这类非 CSS 的东西 */
  let resolvedTheme = $state<'light' | 'dark'>('dark');
  const brandResolved = $derived(resolvedTheme === 'light' ? brandLightUrl : brandUrl);

  // 配置一变就同步（保存设置后立即生效）：网页内容用 data-theme，
  // 原生窗口外框交给系统命令，图标也一起换，否则浅色界面里会挂一块深色图标。
  $effect(() => {
    const theme = (snapshot?.config.theme ?? 'system').trim().toLowerCase() || 'system';
    applyTheme(theme);
    void api.applyWindowTheme(theme).catch(() => {});

    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const sync = () => {
      resolvedTheme =
        theme === 'light' ? 'light' : theme === 'dark' ? 'dark' : mq.matches ? 'dark' : 'light';
    };
    sync();
    mq.addEventListener('change', sync);
    return () => mq.removeEventListener('change', sync);
  });

  function setLang(next: Lang) {
    lang = next;
    localStorage.setItem('dshla.lang', next);
  }

  function toggleLang() {
    setLang(lang === 'zh' ? 'en' : 'zh');
  }

  /** 向导里设置「数据目录树根」：与设置页同一个命令 */
  async function saveRoot(root: string) {
    await api.setConfig({ homeRoot: root });
    await refreshOnboarding();
  }

  const activeViews = $derived(snapshot?.instances.filter((v) => !v.instance.archived) ?? []);
  const archivedViews = $derived(snapshot?.instances.filter((v) => v.instance.archived) ?? []);
  const selectedView = $derived(snapshot?.instances.find((v) => v.instance.id === selectedId) ?? null);
  const runningCount = $derived(activeViews.filter((v) => v.running).length);

  /** 一个可用版本都没有：连新建实例都做不了，得先把用户引到版本页 */
  const noVersionWarning = $derived(
    snapshot ? !snapshot.versions.some((v) => v.valid) : false
  );

  const defaultHomeWarning = $derived.by(() => {
    if (!snapshot) return null;
    // 「上次用过」模式没有固定默认环境，不该报「没有对应实例」
    if (snapshot.config.defaultHomeMode === 'last') return null;
    const home = snapshot.config.defaultHome;
    if (!home) return null;
    const has = snapshot.instances.some((v) => sameHome(v.instance.home, home));
    return has ? null : home;
  });

  const unknownPointerWarning = $derived.by(() => {
    if (!snapshot) return null;
    const home = snapshot.pointer.home;
    if (!home) return null;
    if (snapshot.running.length > 0) return null;
    const has = snapshot.instances.some((v) => sameHome(v.instance.home, home));
    return has ? null : home;
  });

  /** 启动器自身有新版本：顶部给一条绿色提示（更新动作在设置页；已在该页就不重复） */
  const updateBanner = $derived(Boolean(online.update?.hasUpdate) && view !== 'settings');

  /** 顶部横幅：优先级 danger > warn > info > success；同级保持声明顺序 */
  type BannerLevel = 'danger' | 'warn' | 'info' | 'success';
  interface BannerAction {
    label: string;
    cls?: string;
    run: () => void;
  }
  interface BannerItem {
    id: string;
    level: BannerLevel;
    /** 颜色变体类名（空串 = 默认黄条） */
    cls: string;
    text: string;
    /** 进度类横幅左侧的脉冲圆点 */
    dot?: boolean;
    action?: BannerAction;
  }
  const BANNER_RANK: Record<BannerLevel, number> = { danger: 0, warn: 1, info: 2, success: 3 };
  /** 顶部最多同时显示几条；其余折成一行「+N 条提示」，用户可展开 */
  const MAX_BANNERS = 2;
  let showAllBanners = $state(false);

  const restartingView = $derived(
    snapshot?.instances.find((v) => v.instance.id === restartingId) ?? null
  );

  const bannerList = $derived.by<BannerItem[]>(() => {
    const items: BannerItem[] = [];
    // 提权与「指针不可写」互斥：前者正是后者的处理建议，同时出现只会重复
    if (permission?.needsElevation && !permission.isAdmin) {
      items.push({
        id: 'permission',
        level: 'danger',
        cls: 'banner-danger',
        text: t('perm.banner'),
        action: { label: t('perm.relaunch'), cls: 'primary', run: relaunchAsAdmin }
      });
    } else if (snapshot && !snapshot.pointer.writable) {
      items.push({
        id: 'pointer-unwritable',
        level: 'warn',
        cls: '',
        text: t('warn.pointerUnwritable', { path: shortPath(snapshot.pointer.path, 60) })
      });
    }
    // 重启中与安全模式互斥：重启完成后才知道是否进了安全模式
    if (restartingView) {
      items.push({
        id: 'restarting',
        level: 'info',
        cls: 'banner-info',
        text: t('restart.banner.restarting', { name: restartingView.instance.name }),
        dot: true
      });
    } else if (safeModeView) {
      items.push({
        id: 'safe-mode',
        level: 'warn',
        cls: 'banner-warn',
        text: t('restart.banner.safe', { name: safeModeView.instance.name }),
        action: {
          label: t('restart.banner.exitSafe'),
          run: () => restartInstance(safeModeView!.instance.id, 'exitSafe')
        }
      });
    }
    // 没有可用版本时，「默认 home 无实例」没有意义（用户还建不了实例）
    if (noVersionWarning) {
      items.push({
        id: 'no-version',
        level: 'warn',
        cls: 'banner-warn',
        text: t('warn.noVersion'),
        action: { label: t('warn.noVersionAction'), run: () => go('versions') }
      });
    } else if (defaultHomeWarning) {
      items.push({
        id: 'default-home',
        level: 'warn',
        cls: '',
        text: t('warn.defaultHomeNoInstance', { home: shortPath(defaultHomeWarning, 52) }),
        action: {
          label: t('warn.defaultHomeAction'),
          run: () => createFromDefaultHome(defaultHomeWarning!)
        }
      });
    }
    if (unknownPointerWarning) {
      items.push({
        id: 'unknown-pointer',
        level: 'warn',
        cls: '',
        text: t('warn.unknownPointer', { home: shortPath(unknownPointerWarning, 52) }),
        action: { label: t('warn.unknownPointerAction'), run: restorePointer }
      });
    }
    if (updateBanner) {
      items.push({
        id: 'update',
        level: 'success',
        cls: 'banner-success',
        text: t('update.banner'),
        action: { label: t('update.bannerAction'), run: () => go('settings') }
      });
    }
    return items.sort((a, b) => BANNER_RANK[a.level] - BANNER_RANK[b.level]);
  });

  const visibleBanners = $derived(showAllBanners ? bannerList : bannerList.slice(0, MAX_BANNERS));
  const hiddenBannerCount = $derived(bannerList.length - Math.min(bannerList.length, MAX_BANNERS));

  const queueText = $derived.by(() => {
    if (!snapshot || snapshot.queue.length === 0) return t('footer.queueEmpty');
    const names = snapshot.queue.map(
      (id) => snapshot?.instances.find((v) => v.instance.id === id)?.instance.name ?? id
    );
    return t('footer.queue', { items: names.join(' → ') });
  });

  const lastLaunch = $derived.by(() => {
    if (!snapshot) return null;
    let best: InstanceView | null = null;
    for (const v of snapshot.instances) {
      const at = v.instance.lastLaunchAt;
      if (!at) continue;
      if (!best || (best.instance.lastLaunchAt ?? '') < at) best = v;
    }
    return best;
  });

  const dialogView = $derived.by(() => {
    if (!dialog || !('id' in dialog) || !snapshot) return null;
    return snapshot.instances.find((v) => v.instance.id === (dialog as { id: string }).id) ?? null;
  });

  const forceStopDialog = $derived(dialog?.kind === 'forceStop' ? dialog : null);

  async function onLaunch(id: string) {
    await guarded(() => api.launch(id));
  }

  async function onStop(id: string) {
    await guarded(async () => {
      const outcome = await api.stop(id, false);
      if (outcome.needsForce) {
        dialog = { kind: 'forceStop', id, pid: outcome.pid };
        return;
      }
      if (outcome.stopped) notify(t('toast.stopped'));
    });
  }

  async function onForceStop() {
    if (!dialog || dialog.kind !== 'forceStop') return;
    const id = dialog.id;
    dialog = null;
    await guarded(async () => {
      await api.stop(id, true);
      notify(t('toast.stopped'));
    });
  }

  async function onCancel(id: string) {
    await guarded(() => api.cancel(id));
  }

  async function onArchive(id: string, archived: boolean) {
    await guarded(async () => {
      await api.archiveInstance(id, archived);
      notify(archived ? t('toast.archived') : t('toast.unarchived'));
    });
  }

  async function onDelete(id: string) {
    dialog = { kind: 'delete', id };
  }

  async function doDelete(id: string, deleteData: boolean) {
    await guarded(async () => {
      await api.deleteInstance(id, deleteData);
      if (selectedId === id) selectedId = null;
      dialog = null;
      notify(t('toast.deleted'));
    });
  }

  async function saveInstance(payload: {
    id: string;
    name: string;
    version: string;
    home: string;
    notes: string;
    isNew: boolean;
    archived: boolean;
  }) {
    const inst = await api.saveInstance(payload);
    selectedId = inst.id;
    if (payload.isNew) dialog = null;
    notify(t('detail.saved'));
    await refresh();
  }

  async function saveSettings(patch: ConfigPatch) {
    // 后端会把输入归一化（去掉尾部 \ 或 /），所以把落盘后的值交回设置页，
    // 否则草稿与已保存值永远差一个斜杠，"有未保存的修改"就再也消不掉。
    const saved = await api.setConfig(patch);
    notify(t('toast.settingsSaved'));
    await refresh();
    return saved;
  }

  /** 切视图并同步到 hash（可分享、可刷新保持） */
  function go(next: View) {
    view = next;
    if (location.hash !== `#${next}`) {
      history.replaceState(null, '', `#${next}`);
    }
  }

  async function relaunchAsAdmin() {
    try {
      const ok = await api.relaunchElevated();
      notify(ok ? t('perm.relaunched') : t('perm.relaunch'), ok ? 'ok' : 'err');
    } catch (err) {
      notify(errorText(err as UiError), 'err');
    }
  }

  async function restartInstance(id: string, mode: 'normal' | 'safe' | 'exitSafe') {
    restartingId = id;
    await guarded(async () => {
      notify(t('toast.restarting'));
      await api.restartInstance(id, mode);
    });
  }

  // 重启提示条的生命周期：实例进入 running 或启动失败即收起
  $effect(() => {
    if (!restartingId || !snapshot) return;
    const view = snapshot.instances.find((v) => v.instance.id === restartingId);
    if (view && (view.running || view.launch.phase === 'failed')) {
      restartingId = null;
    }
  });

  async function restorePointer() {
    await guarded(async () => {
      await api.restorePointer();
      notify(t('toast.pointerRestored'));
    });
  }

  /** 设置页「重新运行初始化向导」：清 skippedAt/步骤后把面板重新打开 */
  async function rerunOnboarding() {
    try {
      onboarding = await api.onboardingReset();
      await refresh();
    } catch (err) {
      notify(errorText(err as UiError), 'err');
    }
  }

  async function openPath(path: string, create: boolean) {
    await guarded(() => api.openPath(path, create));
  }

  async function copyText(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      notify(t('toast.copied'));
    } catch {
      /* 剪贴板不可用时静默 */
    }
  }

  function createFromDefaultHome(home: string) {
    const last = home.split('\\').filter(Boolean).pop() ?? '';
    const core = last.replace(/^\./, '').replace(/^dsh-?/, '');
    const id = (core || 'default').toLowerCase().replace(/[^a-z0-9-]/g, '-');
    dialog = { kind: 'new', presetHome: home, presetId: id || 'default' };
  }
</script>

<div class="app">
  <header class="titlebar">
    <div class="brand">
      <img class="brand-mark" src={brandResolved} alt="" aria-hidden="true" />
      <div class="brand-text">
        <div class="brand-title">{t('app.title')}</div>
        <div class="brand-sub">{t('app.subtitle')} · {t('app.version', { version: snapshot?.appVersion ?? '—' })}</div>
      </div>
    </div>
    <nav class="nav-tabs" aria-label="main">
      <button class="nav-tab" class:active={view === 'launch'} onclick={() => go('launch')}>
        {t('nav.launch')}
      </button>
      <button class="nav-tab" class:active={view === 'versions'} onclick={() => go('versions')}>
        {t('nav.versions')}
      </button>
      <button class="nav-tab" class:active={view === 'settings'} onclick={() => go('settings')}>
        {t('nav.settings')}
      </button>
    </nav>
    <div class="header-actions">
      <button class="btn ghost" onclick={toggleLang}>{t('header.lang')}</button>
      <button class="btn ghost" onclick={() => refresh()}>{t('header.refresh')}</button>
      {#if view === 'launch'}
        <button class="btn primary md" onclick={() => (dialog = { kind: 'new' })}>
          <Icon name="plus" width={1.5} />
          {t('header.new')}
        </button>
      {/if}
    </div>
  </header>

  <!-- 提示条：三视图常驻（讲的是全局约束） -->
  <div class="notice notice-ticker" role="status">
    <span class="notice-mark" aria-hidden="true">i</span>
    {#key noticeIndex}
      <span class="notice-text" title={t(NOTICES[noticeIndex])} in:fly={{ y: 6, duration: 220 }}
        >{t(NOTICES[noticeIndex])}</span
      >
    {/key}
    <button class="notice-next" onclick={advanceNotice} title={t('notice.nextHint')}>
      {t('notice.next')}
    </button>
  </div>

  <!-- 全局指针条：三视图常驻。只放在启动页会让另外两页的内容整体上移约 36px，
       三个页头就不在同一水平线上了（这是"统一页头位置"的一部分，不只是标题本身）。 -->
  <div class="pointerbar"><span class="pointer-label">{t('pointer.label')}</span>
    <span class="pointer-arrow">→</span>
    <span class="pointer-value" class:missing={!snapshot?.pointer.home} title={snapshot?.pointer.path ?? ''}>
      {snapshot?.pointer.home ?? t('pointer.missing')}
    </span>
    {#if snapshot && !snapshot.pointer.writable}
      <span class="pointer-badge">{t('pointer.unwritable')}</span>
    {/if}
    <span class="spacer"></span>
    <span class="pointer-badge" title={t('pointer.hint')}>{snapshot?.pointer.path ?? ''}</span>
    <button
      class="btn tiny ghost"
      onclick={restorePointer}
      disabled={!snapshot || snapshot.config.defaultHomeMode === 'last'}
      title={snapshot?.config.defaultHomeMode === 'last' ? t('pointer.restoreDisabled') : ''}
    >
      {t('pointer.restore')}
    </button>
  </div>

  <!-- 顶部横幅：按优先级排序，最多显示 2 条；其余折成一行「+N 条提示」，用户可展开。
       条数上限是为内容区让出高度：最坏情况曾有 5 条同时成立（≈240px），把启动页列表压掉三分之一。 -->
  {#each visibleBanners as banner (banner.id)}
    <div class="banner {banner.cls}" role="status">
      {#if banner.dot}<span class="banner-dot" aria-hidden="true"></span>{/if}
      <span>{banner.text}</span>
      {#if banner.action}
        <span class="spacer"></span>
        <button class="btn tiny {banner.action.cls ?? 'ghost'}" onclick={banner.action.run}>
          {banner.action.label}
        </button>
      {/if}
    </div>
  {/each}

  {#if hiddenBannerCount > 0 || showAllBanners}
    <button
      class="banner-fold"
      aria-expanded={showAllBanners}
      onclick={() => (showAllBanners = !showAllBanners)}
    >
      <span class="caret" aria-hidden="true"><Icon name="chevron-right" width={1.5} /></span>
      {showAllBanners ? t('banner.less') : t('banner.more', { count: hiddenBannerCount })}
    </button>
  {/if}


  {#if view === 'launch'}

  <main class="main">
    <div class="page-head">
      <h2>{t('nav.launch')}</h2>
      <span class="field-hint">{t('footer.counts', { running: runningCount, total: activeViews.length })}</span>
    </div>
    <section class="list-pane">
      <div class="pane-head">
        <span>{t('list.title')}</span>
      </div>

      <div class="list">
        {#if booting}
          <div class="empty">…</div>
        {:else if loadError}
          <div class="empty error-text">{loadError}</div>
        {:else if activeViews.length === 0}
          <div class="empty">{t('list.empty')}</div>
        {:else}
          {#each activeViews as view (view.instance.id)}
            <InstanceRow
              {view}
              {t}
              {now}
              selected={selectedId === view.instance.id}
              onSelect={(id) => (selectedId = id)}
              onLaunch={onLaunch}
              onStop={onStop}
              onRestart={restartInstance}
              onCancel={onCancel}
              onArchive={onArchive}
              onDelete={onDelete}
            />
          {/each}
        {/if}

        {#if archivedViews.length > 0}
          <div
            class="archive-toggle"
            role="button"
            tabindex="0"
            aria-expanded={showArchived}
            onclick={() => (showArchived = !showArchived)}
            onkeydown={(e) => {
              if (e.key === 'Enter' || e.key === ' ') showArchived = !showArchived;
            }}
          >
            <span class="caret" aria-hidden="true"><Icon name="chevron-right" width={1.5} /></span>
            <span>{t('list.archivedCount', { count: archivedViews.length })}</span>
          </div>
          {#if showArchived}
            {#each archivedViews as view (view.instance.id)}
              <InstanceRow
                {view}
                {t}
                {now}
                selected={selectedId === view.instance.id}
                onSelect={(id) => (selectedId = id)}
                onLaunch={onLaunch}
                onStop={onStop}
                onRestart={restartInstance}
                onCancel={onCancel}
                onArchive={onArchive}
                onDelete={onDelete}
              />
            {/each}
          {/if}
        {/if}
      </div>
    </section>

    {#if selectedView}
      <DetailsPane
        view={selectedView}
        versions={snapshot?.versions ?? []}
        {t}
        {now}
        onSaved={() => notify(t('detail.saved'))}
        onOpenPath={openPath}
        onCopy={copyText}
        onDelete={onDelete}
        onLaunch={onLaunch}
        onStop={onStop}
        onRestart={restartInstance}
        save={saveInstance}
        logsDir={snapshot?.logDir ?? ''}
      />
    {:else}
      <aside class="details">
        <div class="details-title">{t('detail.title')}</div>
        <div class="empty">{t('detail.empty')}</div>
      </aside>
    {/if}
  </main>

  <footer class="footer">
    <span>{queueText}</span>
    <span class="grow">
      {#if lastLaunch}
        {t('footer.last', {
          name: lastLaunch.instance.name,
          time: lastLaunch.instance.lastLaunchAt?.slice(11, 16) ?? ''
        })}
      {:else}
        {t('footer.noLast')}
      {/if}
    </span>
    <span title={snapshot?.dataDir ?? ''}>{snapshot?.versionsDir ?? ''}</span>
  </footer>
  {:else if view === 'versions'}
    <VersionView
      versions={snapshot?.versions ?? []}
      downloadMirror={snapshot?.config.downloadMirror ?? ''}
      {t}
      onChanged={() => refresh()}
      onNotify={notify}
    />
  {:else}
    {#if snapshot}
      <SettingsView
        config={snapshot.config}
        userProfile={snapshot.userProfile}
        {lang}
        dataDir={snapshot.dataDir}
        versionsDir={snapshot.versionsDir}
        logDir={snapshot.logDir}
        {t}
        onSave={saveSettings}
        onToggleLang={toggleLang}
        onRerunOnboarding={rerunOnboarding}
        onOpenPath={(p, create) => openPath(p, create ?? false)}
      />
    {:else}
      <div class="page"><div class="empty">…</div></div>
    {/if}
  {/if}
</div>

<!-- 初始化向导：盖在主界面上，首次使用时自动出现 -->
{#if onboarding}
  <OnboardingPanel
    view={onboarding}
    {lang}
    {t}
    onSetLang={setLang}
    onSaveRoot={saveRoot}
    onClose={() => {
      onboarding = null;
      void refresh();
    }}
    onOpenVersions={() => {
      onboarding = null;
      go('versions');
    }}
    onCreateInstance={() => {
      // 向导收起，直接打开主界面的「新建实例」对话框（用户熟悉的那个流程）
      onboarding = null;
      dialog = { kind: 'new' };
      void refresh();
    }}
    onNotify={notify}
    onRefresh={refreshOnboarding}
  />
{/if}

{#if toast}
  <div class="toast" class:error={toast.kind === 'err'} role="status">{toast.text}</div>
{/if}

{#if dialog?.kind === 'new'}
  <InstanceDialog
    mode="new"
    versions={snapshot?.versions ?? []}
    userProfile={snapshot?.userProfile ?? ''}
    homeRoot={snapshot?.config.homeRoot ?? ''}
    defaultHome={snapshot?.config.defaultHome ?? ''}
    initialId={dialog.presetId}
    initialHome={dialog.presetHome}
    {t}
    onClose={() => (dialog = null)}
    onSubmit={saveInstance}
  />
{:else if dialog?.kind === 'edit' && dialogView}
  <InstanceDialog
    mode="edit"
    instance={dialogView.instance}
    versions={snapshot?.versions ?? []}
    userProfile={snapshot?.userProfile ?? ''}
    homeRoot={snapshot?.config.homeRoot ?? ''}
    defaultHome={snapshot?.config.defaultHome ?? ''}
    {t}
    onClose={() => (dialog = null)}
    onSubmit={saveInstance}
  />
{:else if dialog?.kind === 'delete' && dialogView}
  <DeleteDialog view={dialogView} {t} onClose={() => (dialog = null)} onConfirm={doDelete} />
{:else if forceStopDialog}
  <Modal title={t('dialog.forceStop.title')} onClose={() => (dialog = null)}>
    <div class="field-hint">
      {t('dialog.forceStop.hint', {
        name: snapshot?.instances.find((v) => v.instance.id === forceStopDialog.id)?.instance.name ?? '',
        pid: forceStopDialog.pid ?? '?'
      })}
    </div>
    <div class="modal-foot">
      <button class="btn ghost" onclick={() => (dialog = null)}>{t('dialog.cancel')}</button>
      <button class="btn danger" onclick={onForceStop}>{t('dialog.forceStop.confirm')}</button>
    </div>
  </Modal>
{/if}
