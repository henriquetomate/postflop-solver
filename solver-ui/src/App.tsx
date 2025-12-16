import { useEffect, useRef } from "react";
import { GameManager } from "../../solver-wasm/pkg/solver_wasm";

const App = () => {
  const solverRef = useRef<GameManager | null>(null);

  async function initSolver() {
    const solver = new GameManager();
    solverRef.current = solver;
  }

  useEffect(() => {
    initSolver();
  }, []);

  return (
    <>
      <div>Solver</div>
    </>
  )
}

export default App
