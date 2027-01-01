import { afterEach, describe, expect, it, vi } from 'vitest';
import { connectTransient, type StreamTicket } from './apiV2';

class Socket {
  onmessage?: (event: { data: string }) => void;
  onclose?: () => void;
  close = vi.fn(() => this.onclose?.());

  sendFrame(frame: object) {
    this.onmessage?.({ data: JSON.stringify({ run_id: 'sample', ...frame }) });
  }
}

function open() {
  vi.stubGlobal('window', { location: { origin: 'https://example.test' } });
  vi.stubGlobal('WebSocket', Socket);
  const handle = vi.fn();
  const interrupted = vi.fn();
  const socket = connectTransient({
    stream_path: '/api/v2/runs/sample/stream', run_id: 'sample',
  } as StreamTicket, handle, interrupted) as unknown as Socket;
  return { socket, handle, interrupted };
}

afterEach(() => vi.unstubAllGlobals());

const step = { status: 'step_accepted', step: { time_s: 200 } };
const terminal = { status: 'not_converged', reason: 'stopped', accepted_step_count: 7, last_accepted_time_s: 350 };

describe('transient progress on a WebSocket', () => {
  it('accepts a failed run that advanced past its last requested output', () => {
    const { socket, handle, interrupted } = open();
    socket.sendFrame(step);
    socket.sendFrame(terminal);
    socket.sendFrame(step);
    socket.close();
    expect(handle).toHaveBeenCalledTimes(2);
    expect(interrupted).not.toHaveBeenCalled();
  });

  it('accepts a refusal before the first step, even without the optional count', () => {
    const { socket, handle, interrupted } = open();
    socket.sendFrame({ status: 'ill_posed', reason: 'invalid', last_accepted_time_s: null });
    socket.close();
    expect(handle).toHaveBeenCalledOnce();
    expect(interrupted).not.toHaveBeenCalled();
  });

  it.each([
    { ...step, run_id: 'other' },
    { ...step, last_accepted_time_s: 200 },
    { status: 'step_accepted' },
    step,
    { status: 'converged' },
    { ...terminal, step: step.step },
    { ...terminal, accepted_step_count: 0 },
    { ...terminal, last_accepted_time_s: 100 },
    { ...terminal, last_accepted_time_s: null },
  ])('does not deliver an inconsistent frame %# or subsequent queued frames', frame => {
    const { socket, handle, interrupted } = open();
    socket.sendFrame(step);
    socket.sendFrame(frame);
    socket.sendFrame(terminal);
    expect(handle).toHaveBeenCalledOnce();
    expect(interrupted).toHaveBeenCalledOnce();
  });

  it('reports an interruption when the terminal handler failed', () => {
    const { socket, handle, interrupted } = open();
    handle.mockImplementation(() => { throw new Error('incomplete report'); });
    socket.sendFrame(terminal);
    expect(interrupted).toHaveBeenCalledOnce();
  });
});
