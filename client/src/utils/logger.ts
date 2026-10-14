type LogFields = {
  request_id?: string;
  message?: string;
  who?: { user_id?: string | null; ip?: string | null };
  where?: { path?: string; method?: string; status?: number };
  what?: { outcome?: string; reason?: string };
};

type Level = "info" | "warn" | "error";

function emit(level: Level, event: string, fields: LogFields) {
  console.log(
    JSON.stringify({
      timestamp: new Date().toISOString(),
      level,
      service: "soliloquio-client",
      event,
      ...fields,
    }),
  );
}

export const logger = {
  info(event: string, fields: LogFields = {}) {
    emit("info", event, fields);
  },
  warn(event: string, fields: LogFields = {}) {
    emit("warn", event, fields);
  },
  error(event: string, fields: LogFields = {}) {
    emit("error", event, fields);
  },
};
