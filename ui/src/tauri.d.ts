interface Window {
  __TAURI__: TauriApi;
}

interface TauriApi {
  core: {
    invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T>;
  };
  event: {
    listen<T>(
      event: string,
      handler: (event: { payload: T }) => void,
    ): Promise<() => void>;
  };
  app: {
    getVersion(): Promise<string>;
  };
}
