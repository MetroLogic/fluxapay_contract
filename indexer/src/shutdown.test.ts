import { createGracefulShutdown } from "./shutdown";

describe("createGracefulShutdown", () => {
  it("runs shutdown once and closes the database after listener drain", async () => {
    const steps: string[] = [];
    const shutdown = createGracefulShutdown({
      stopTimers: () => steps.push("stop timers"),
      closeServer: async () => {
        steps.push("close listener");
      },
      drain: async () => {
        steps.push("drain work");
      },
      closeDatabase: async () => {
        steps.push("close database");
      },
    });

    const firstCall = shutdown();
    const secondCall = shutdown();
    await Promise.all([firstCall, secondCall, shutdown()]);

    expect(firstCall).toBe(secondCall);
    expect(steps).toEqual(["stop timers", "close listener", "drain work", "close database"]);
  });
});
