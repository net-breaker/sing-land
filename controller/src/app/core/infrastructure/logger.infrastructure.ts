import { invoke } from "@tauri-apps/api/core";

export interface AppLogger {
  trace(...args: unknown[]): void;
  debug(...args: unknown[]): void;
  info(...args: unknown[]): void;
  warn(...args: unknown[]): void;
  error(...args: unknown[]): void;
  fatal(...args: unknown[]): void;
  mark(...args: unknown[]): void;
}

function formatArgs(args: unknown[]): string {
  return args
    .map((arg) => {
      if (typeof arg === "string") return arg;
      if (arg instanceof Error) return arg.message;
      try {
        return JSON.stringify(arg);
      } catch {
        return String(arg);
      }
    })
    .join(" ");
}

function emitLog(level: string, category: string, args: unknown[]): void {
  const message = formatArgs(args);
  switch (level) {
    case "error":
    case "fatal":
      console.error(`[${category}]`, ...args);
      break;
    case "warn":
      console.warn(`[${category}]`, ...args);
      break;
    case "debug":
    case "trace":
      console.debug(`[${category}]`, ...args);
      break;
    default:
      console.info(`[${category}]`, ...args);
      break;
  }
  invoke("log_message", { level, target: category, message }).catch(() => {
    // ignore logging errors outside Tauri runtime
  });
}

export function getLogger(category: string): AppLogger {
  return {
    trace: (...args: unknown[]) => emitLog("trace", category, args),
    debug: (...args: unknown[]) => emitLog("debug", category, args),
    info: (...args: unknown[]) => emitLog("info", category, args),
    warn: (...args: unknown[]) => emitLog("warn", category, args),
    error: (...args: unknown[]) => emitLog("error", category, args),
    fatal: (...args: unknown[]) => emitLog("fatal", category, args),
    mark: (...args: unknown[]) => emitLog("info", category, args)
  };
}

export abstract class LoggerInfrastructure {}
