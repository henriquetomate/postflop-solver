/* tslint:disable */
/* eslint-disable */

export class GameManager {
  free(): void;
  [Symbol.dispose](): void;
  solve_step(iteration: number): void;
  exploitability(): number;
  allocate_memory(enable_compression: boolean): void;
  constructor();
  finalize(): void;
}

export function init_thread_pool(num_threads: number): void;
