import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  authorize, canApproveRuns, canEditStudies, canValidateNominations, identify, identity, resetIdentity, safeOrigin, studyStorage,
} from './access';

const token = 'z'.repeat(43);
const member = { protected: true, actor: 'alice', role: 'editor' };
afterEach(() => {
  resetIdentity();
  vi.unstubAllGlobals();
});

describe('service access', () => {
  it('keeps network revisions, recent IDs and profiles off disk between protected sessions', async () => {
    const disk = { getItem: vi.fn(), setItem: vi.fn(), removeItem: vi.fn() };
    vi.stubGlobal('window', { localStorage: disk });
    vi.stubGlobal('location', new URL('https://gazflow.example'));
    vi.stubGlobal('fetch', vi.fn()
      .mockResolvedValueOnce(Response.json(member))
      .mockResolvedValueOnce(Response.json({ ...member, actor: 'bob' }))
      .mockResolvedValueOnce(Response.json({ protected: false, actor: null, role: null })));
    expect(studyStorage().getItem('network')).toBeNull();
    await identify(token);
    const previous = studyStorage();
    previous.setItem('network', 'private');
    expect(studyStorage().getItem('network')).toBe('private');
    await identify('y'.repeat(43));
    expect(previous.getItem('network')).toBeNull();
    previous.setItem('network', 'late result from previous session');
    expect(studyStorage().getItem('network')).toBeNull();
    expect(disk.getItem).not.toHaveBeenCalled();
    expect(disk.setItem).not.toHaveBeenCalled();
    await identify();
    expect(studyStorage()).toBe(disk);
  });

  it('matches D06 preparation, nomination and approval capabilities by role', async () => {
    vi.stubGlobal('location', new URL('https://gazflow.example'));
    const request = vi.fn();
    vi.stubGlobal('fetch', request);
    const capabilities = () => [canEditStudies.value, canValidateNominations.value, canApproveRuns.value];
    expect(capabilities()).toEqual([false, false, false]);
    for (const [role, edit, validate] of [
      ['reader', false, false], ['editor', true, false], ['validator', false, true], ['admin', true, true],
    ] as const) {
      request.mockResolvedValueOnce(Response.json({ ...member, role }));
      await identify(token);
      expect(capabilities()).toEqual([edit, validate, validate]);
    }
    request.mockResolvedValueOnce(Response.json({ protected: false, actor: null, role: null }));
    await identify();
    expect(capabilities()).toEqual([true, true, false]);
  });

  it('drops a verification response arriving after session reset', async () => {
    vi.stubGlobal('location', new URL('https://gazflow.example'));
    let finish!: (response: Response) => void;
    const pendingResponse = new Promise<Response>(resolve => { finish = resolve; });
    vi.stubGlobal('fetch', vi.fn().mockReturnValue(pendingResponse));
    const pending = identify(token);
    resetIdentity();
    finish(Response.json(member));
    expect(await pending).toBe(false);
    expect(identity.value).toBeUndefined();
    expect(authorize('/networks')).toBeUndefined();
  });

  it('only carries a credential for a confirmed protected service', async () => {
    const request = vi.fn().mockResolvedValue(Response.json(member));
    vi.stubGlobal('fetch', request);
    vi.stubGlobal('location', new URL('https://gazflow.example'));
    await identify(token);
    expect(request).toHaveBeenCalledWith('/api/v2/identity', expect.objectContaining({
      headers: { Authorization: 'Bearer ' + token }, redirect: 'error',
    }));
    expect(identity.value).toEqual(member);
    expect(authorize('/networks')).toBe('Bearer ' + token);
    expect(() => authorize('//outside.test')).toThrow();
    expect(() => authorize('https://outside.test')).toThrow();
    resetIdentity();
    expect(authorize('/networks')).toBeUndefined();
  });

  it('distinguishes anonymous, refused and malformed responses', async () => {
    vi.stubGlobal('location', new URL('http://127.0.0.1:19873'));
    const request = vi.fn()
      .mockResolvedValueOnce(Response.json({ protected: false, actor: null, role: null }))
      .mockResolvedValueOnce(new Response(null, { status: 401 }))
      .mockResolvedValueOnce(Response.json({ ...member, role: 'other' }));
    vi.stubGlobal('fetch', request);
    await identify();
    expect(identity.value?.protected).toBe(false);
    expect(await identify(token)).toBe(false);
    expect(identity.value).toBeUndefined();
    await expect(identify(token)).rejects.toThrow();
    expect(authorize('/networks')).toBeUndefined();
  });

  it('rejects credentials over remote HTTP and invalid token text before transmission', async () => {
    const request = vi.fn();
    vi.stubGlobal('fetch', request);
    vi.stubGlobal('location', new URL('http://gazflow.example'));
    expect(safeOrigin(location)).toBe(false);
    await expect(identify(token)).rejects.toThrow();
    vi.stubGlobal('location', new URL('https://gazflow.example'));
    await expect(identify('invalid')).rejects.toThrow();
    expect(request).not.toHaveBeenCalled();
  });
});
