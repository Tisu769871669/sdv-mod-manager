// 角色图鉴的图片懒加载：只有渲染出来（= 虚拟滚动的可见区 + 少量预读）的卡片才请求图片。
// · 同一帧内的请求合并，按模组分组，每批 ≤ 24 张调用 read_preview_images（后端上限 32）
// · 同时最多 2 批在途；排队时卡片被滚出去（引用计数归零）就不再请求
// · 一批里有一张读不出来时后端整批报错：拆成单张重试，只把真正坏的那张标记为失败
// · 结果按 LRU 缓存（最多 600 张），滚回来立即显示
import { useEffect, useSyncExternalStore } from "react";
import { api } from "./tauri-bridge";

export interface NpcImageRef {
  suite_key: string | null;
  asset_id: string | null;
  data_url?: string | null;
}

const BATCH = 24;
const MAX_INFLIGHT = 2;
const MAX_CACHE = 600;

/** 值：string = data URL；null = 读取失败 */
const cache = new Map<string, string | null>();
const listeners = new Map<string, Set<() => void>>();
const wanted = new Map<string, number>();
const inflight = new Set<string>();
const solo = new Set<string>();
const queue: { suite: string; id: string; key: string }[] = [];
/** 已在队列里的 key（开发模式 StrictMode 会把 effect 跑两遍，避免同一张图排两次） */
const queued = new Set<string>();
let running = 0;
let scheduled = false;
/** 只给测试 / 调试看：总共发了几次请求、读了几张图 */
export const npcImageStats = { calls: 0, images: 0 };
if (typeof window !== "undefined") (window as unknown as { __npcImageStats?: typeof npcImageStats }).__npcImageStats = npcImageStats;

const keyOf = (suite: string, id: string) => `${suite}\u0001${id}`;

function emit(key: string) {
  listeners.get(key)?.forEach((f) => f());
}

function put(key: string, v: string | null) {
  cache.delete(key);
  cache.set(key, v);
  if (cache.size > MAX_CACHE) {
    for (const k of cache.keys()) {
      if (cache.size <= MAX_CACHE) break;
      if (!(wanted.get(k) ?? 0)) cache.delete(k);
    }
  }
  emit(key);
}

function schedule() {
  if (scheduled) return;
  scheduled = true;
  requestAnimationFrame(() => {
    scheduled = false;
    pump();
  });
}

function pump() {
  while (running < MAX_INFLIGHT && queue.length) {
    // 丢掉已经不需要的（卡片滚出去了）和已经有结果的
    while (queue.length && (cache.has(queue[0].key) || !(wanted.get(queue[0].key) ?? 0) || inflight.has(queue[0].key))) queued.delete(queue.shift()!.key);
    if (!queue.length) break;
    const suite = queue[0].suite;
    const limit = solo.has(queue[0].key) ? 1 : BATCH;
    const batch: { id: string; key: string }[] = [];
    for (let i = 0; i < queue.length && batch.length < limit; ) {
      const q = queue[i];
      const usable = !cache.has(q.key) && (wanted.get(q.key) ?? 0) > 0 && !inflight.has(q.key);
      if (q.suite === suite && usable && (limit === 1 || !solo.has(q.key))) {
        batch.push(q);
        queue.splice(i, 1);
        queued.delete(q.key);
      } else i++;
    }
    if (!batch.length) continue;
    batch.forEach((b) => inflight.add(b.key));
    running++;
    npcImageStats.calls++;
    api
      .readPreviewImages({ suite_key: suite, asset_ids: batch.map((b) => b.id) })
      .then((r) => {
        for (const b of batch) {
          const url = r[b.id];
          if (url) npcImageStats.images++;
          put(b.key, url ?? null);
        }
      })
      .catch(() => {
        if (batch.length === 1) put(batch[0].key, null);
        else
          for (const b of batch) {
            solo.add(b.key);
            queued.add(b.key);
            queue.push({ suite, ...b });
          }
      })
      .finally(() => {
        batch.forEach((b) => inflight.delete(b.key));
        running--;
        schedule();
      });
  }
}

function request(suite: string, id: string) {
  const key = keyOf(suite, id);
  if (cache.has(key) || inflight.has(key) || queued.has(key)) return;
  queued.add(key);
  queue.push({ suite, id, key });
  schedule();
}

function subscribe(key: string, cb: () => void) {
  let set = listeners.get(key);
  if (!set) listeners.set(key, (set = new Set()));
  set.add(cb);
  return () => {
    set.delete(cb);
    if (!set.size) listeners.delete(key);
  };
}

const noop = () => () => {};

/**
 * 读一张模组图片：内联 data_url 直接用；否则可见时排队批量读取。
 * 返回 undefined = 还在加载，null = 读不出来，string = 可以显示。
 */
export function useNpcImage(ref: NpcImageRef | null | undefined): string | null | undefined {
  const inline = ref?.data_url ?? null;
  const suite = !inline && ref?.suite_key && ref.asset_id ? ref.suite_key : null;
  const id = suite ? ref!.asset_id! : null;
  const key = suite && id ? keyOf(suite, id) : null;
  const value = useSyncExternalStore(
    key ? (cb) => subscribe(key, cb) : noop,
    () => (key ? cache.get(key) : undefined),
  );
  useEffect(() => {
    if (!key || !suite || !id) return;
    wanted.set(key, (wanted.get(key) ?? 0) + 1);
    request(suite, id);
    return () => {
      const n = (wanted.get(key) ?? 1) - 1;
      if (n <= 0) wanted.delete(key);
      else wanted.set(key, n);
    };
  }, [key, suite, id]);
  if (inline) return inline;
  if (!key) return null;
  return value;
}

/** 手动刷新图鉴时清掉缓存（比如刚换了立绘文件） */
export function clearNpcImages() {
  cache.clear();
  solo.clear();
  for (const key of wanted.keys()) {
    const [suite, id] = key.split("\u0001");
    request(suite, id);
    emit(key);
  }
}
