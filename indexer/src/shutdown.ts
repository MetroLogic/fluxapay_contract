export interface GracefulShutdownSteps {
  stopTimers(): void;
  closeServer(): Promise<void>;
  drain(): Promise<void>;
  closeDatabase(): Promise<void>;
}

export function createGracefulShutdown(
  steps: GracefulShutdownSteps,
): () => Promise<void> {
  let shutdownPromise: Promise<void> | null = null;

  return () => {
    if (shutdownPromise) return shutdownPromise;

    shutdownPromise = (async () => {
      try {
        steps.stopTimers();
        await steps.closeServer();
      } finally {
        try {
          await steps.drain();
        } finally {
          await steps.closeDatabase();
        }
      }
    })();

    return shutdownPromise;
  };
}
