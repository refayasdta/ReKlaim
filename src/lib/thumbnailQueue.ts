import { ipc } from "./ipc";

const MAX_CONCURRENT_ADB_THUMBS = 3;
const MAX_MEMORY_CACHE_ENTRIES = 1600;

interface QueueJob {
  key: string;
  serial: string;
  path: string;
  mediaKind: string;
  highRes: boolean;
  listeners: Set<(result: string | null) => void>;
}

const memoryCache = new Map<string, string | null>();
const waitingQueue: QueueJob[] = [];
const activeJobs = new Map<string, QueueJob>();
let activeCount = 0;

function buildKey(serial: string, path: string, highRes: boolean): string {
  return `${serial}|${highRes ? "hi" : "lo"}|${path}`;
}

function setCached(key: string, value: string | null) {
  if (memoryCache.has(key)) {
    memoryCache.delete(key);
  } else if (memoryCache.size >= MAX_MEMORY_CACHE_ENTRIES) {
    const oldestKey = memoryCache.keys().next().value;
    if (oldestKey !== undefined) {
      memoryCache.delete(oldestKey);
    }
  }
  memoryCache.set(key, value);
}

export function getCachedGalleryThumbnail(
  serial: string,
  path: string,
  highRes = false
): { hit: boolean; value: string | null } {
  const key = buildKey(serial, path, highRes);
  if (memoryCache.has(key)) {
    return { hit: true, value: memoryCache.get(key) ?? null };
  }
  return { hit: false, value: null };
}

function pumpQueue() {
  while (activeCount < MAX_CONCURRENT_ADB_THUMBS && waitingQueue.length > 0) {
    const job = waitingQueue.shift();
    if (!job) break;
    if (job.listeners.size === 0) {
      continue;
    }

    activeCount += 1;
    activeJobs.set(job.key, job);

    ipc
      .getGalleryThumbnail(job.serial, job.path, job.mediaKind, job.highRes)
      .then((res) => {
        setCached(job.key, res);
        job.listeners.forEach((cb) => cb(res));
      })
      .catch(() => {
        job.listeners.forEach((cb) => cb(null));
      })
      .finally(() => {
        activeJobs.delete(job.key);
        activeCount = Math.max(0, activeCount - 1);
        pumpQueue();
      });
  }
}

/**
 * Enqueues a thumbnail request capped at 3 concurrent ADB transfers.
 * Returns a cancellation function that drops pending requests if the tile scrolls
 * out of the viewport before a USB slot becomes free.
 */
export function requestGalleryThumbnail(
  serial: string,
  path: string,
  mediaKind: string,
  highRes: boolean,
  onResult: (src: string | null) => void
): () => void {
  const key = buildKey(serial, path, highRes);

  if (memoryCache.has(key)) {
    onResult(memoryCache.get(key) ?? null);
    return () => {};
  }

  const existingActive = activeJobs.get(key);
  if (existingActive) {
    existingActive.listeners.add(onResult);
    return () => {
      existingActive.listeners.delete(onResult);
    };
  }

  const existingWaiting = waitingQueue.find((j) => j.key === key);
  if (existingWaiting) {
    existingWaiting.listeners.add(onResult);
    return () => {
      existingWaiting.listeners.delete(onResult);
      if (existingWaiting.listeners.size === 0) {
        const idx = waitingQueue.indexOf(existingWaiting);
        if (idx !== -1) waitingQueue.splice(idx, 1);
      }
    };
  }

  const listeners = new Set<(result: string | null) => void>([onResult]);
  const job: QueueJob = {
    key,
    serial,
    path,
    mediaKind,
    highRes,
    listeners,
  };
  waitingQueue.push(job);
  pumpQueue();

  return () => {
    listeners.delete(onResult);
    if (listeners.size === 0) {
      const idx = waitingQueue.indexOf(job);
      if (idx !== -1) {
        waitingQueue.splice(idx, 1);
      }
    }
  };
}
