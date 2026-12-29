import { ipc } from "./ipc";

const MAX_CONCURRENT_BATCH_CALLS = 2;
const MAX_ITEMS_PER_BATCH = 16;
const BATCH_FLUSH_DELAY_MS = 12;
const MAX_CONCURRENT_HIGHRES_CALLS = 2;
const MAX_MEMORY_CACHE_ENTRIES = 2400;

interface QueueJob {
  key: string;
  serial: string;
  path: string;
  mediaKind: string;
  mediaId?: number | null;
  highRes: boolean;
  listeners: Set<(result: string | null) => void>;
}

const memoryCache = new Map<string, string | null>();
const waitingGridQueue: QueueJob[] = [];
const waitingHighResQueue: QueueJob[] = [];
const activeJobs = new Map<string, QueueJob>();

let activeBatchCount = 0;
let activeHighResCount = 0;
let flushTimerId: number | null = null;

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

function pumpHighResQueue() {
  while (
    activeHighResCount < MAX_CONCURRENT_HIGHRES_CALLS &&
    waitingHighResQueue.length > 0
  ) {
    const job = waitingHighResQueue.shift();
    if (!job) break;
    if (job.listeners.size === 0) continue;

    activeHighResCount += 1;
    activeJobs.set(job.key, job);

    ipc
      .getGalleryThumbnail(
        job.serial,
        job.path,
        job.mediaKind,
        true,
        job.mediaId
      )
      .then((res) => {
        setCached(job.key, res);
        job.listeners.forEach((cb) => cb(res));
      })
      .catch(() => {
        job.listeners.forEach((cb) => cb(null));
      })
      .finally(() => {
        activeJobs.delete(job.key);
        activeHighResCount = Math.max(0, activeHighResCount - 1);
        pumpHighResQueue();
      });
  }
}

function pumpGridBatches() {
  if (flushTimerId !== null) {
    window.clearTimeout(flushTimerId);
    flushTimerId = null;
  }

  while (
    activeBatchCount < MAX_CONCURRENT_BATCH_CALLS &&
    waitingGridQueue.length > 0
  ) {
    // Drop cancelled jobs at the front
    while (
      waitingGridQueue.length > 0 &&
      waitingGridQueue[0].listeners.size === 0
    ) {
      waitingGridQueue.shift();
    }
    if (waitingGridQueue.length === 0) break;

    const targetSerial = waitingGridQueue[0].serial;
    const batch: QueueJob[] = [];

    for (
      let i = 0;
      i < waitingGridQueue.length && batch.length < MAX_ITEMS_PER_BATCH;
    ) {
      const candidate = waitingGridQueue[i];
      if (candidate.listeners.size === 0) {
        waitingGridQueue.splice(i, 1);
        continue;
      }
      if (candidate.serial === targetSerial) {
        waitingGridQueue.splice(i, 1);
        batch.push(candidate);
      } else {
        i += 1;
      }
    }

    if (batch.length === 0) break;

    activeBatchCount += 1;
    const byPath = new Map<string, QueueJob>();
    for (const job of batch) {
      activeJobs.set(job.key, job);
      byPath.set(job.path, job);
    }

    ipc
      .getGalleryThumbnailsBatch(
        targetSerial,
        batch.map((j) => ({
          path: j.path,
          mediaKind: j.mediaKind,
          mediaId: j.mediaId ?? null,
        })),
        false
      )
      .then((responses) => {
        const resolvedPaths = new Set<string>();
        for (const entry of responses) {
          const job = byPath.get(entry.path);
          if (job) {
            resolvedPaths.add(entry.path);
            setCached(job.key, entry.dataUrl);
            job.listeners.forEach((cb) => cb(entry.dataUrl));
          }
        }
        for (const job of batch) {
          if (!resolvedPaths.has(job.path)) {
            setCached(job.key, null);
            job.listeners.forEach((cb) => cb(null));
          }
        }
      })
      .catch(() => {
        for (const job of batch) {
          job.listeners.forEach((cb) => cb(null));
        }
      })
      .finally(() => {
        for (const job of batch) {
          activeJobs.delete(job.key);
        }
        activeBatchCount = Math.max(0, activeBatchCount - 1);
        pumpGridBatches();
      });
  }
}

function scheduleGridFlush() {
  if (waitingGridQueue.length >= MAX_ITEMS_PER_BATCH) {
    pumpGridBatches();
    return;
  }
  if (flushTimerId === null) {
    flushTimerId = window.setTimeout(() => {
      flushTimerId = null;
      pumpGridBatches();
    }, BATCH_FLUSH_DELAY_MS);
  }
}

/**
 * Enqueues a thumbnail request using micro-batched ADB MediaProvider reads (up to 16 tiles per
 * ADB process, 2 batches concurrently) for fast scrolling, plus a dedicated lane for high-res
 * Lightbox previews.
 */
export function requestGalleryThumbnail(
  serial: string,
  path: string,
  mediaKind: string,
  highRes: boolean,
  onResult: (src: string | null) => void,
  mediaId?: number | null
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

  const targetQueue = highRes ? waitingHighResQueue : waitingGridQueue;
  const existingWaiting = targetQueue.find((j) => j.key === key);
  if (existingWaiting) {
    if (mediaId != null && existingWaiting.mediaId == null) {
      existingWaiting.mediaId = mediaId;
    }
    existingWaiting.listeners.add(onResult);
    return () => {
      existingWaiting.listeners.delete(onResult);
      if (existingWaiting.listeners.size === 0) {
        const idx = targetQueue.indexOf(existingWaiting);
        if (idx !== -1) targetQueue.splice(idx, 1);
      }
    };
  }

  const listeners = new Set<(result: string | null) => void>([onResult]);
  const job: QueueJob = {
    key,
    serial,
    path,
    mediaKind,
    mediaId: mediaId ?? null,
    highRes,
    listeners,
  };
  targetQueue.push(job);

  if (highRes) {
    pumpHighResQueue();
  } else {
    scheduleGridFlush();
  }

  return () => {
    listeners.delete(onResult);
    if (listeners.size === 0) {
      const idx = targetQueue.indexOf(job);
      if (idx !== -1) {
        targetQueue.splice(idx, 1);
      }
    }
  };
}
