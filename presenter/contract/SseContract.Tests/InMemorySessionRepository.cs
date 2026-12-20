using System.Collections.Concurrent;
using Cassandra.Mapping;
using plodo.Backend.Repositories;
using plodo.Backend.Repositories.Model;

namespace SseContract.Tests;

/// <summary>In-memory stand-in for the Cassandra repository. <see cref="DestroyGate"/> lets a test hold DELETE back.</summary>
public sealed class InMemorySessionRepository : ISessionRepository
{
    private readonly ConcurrentDictionary<string, Session> _sessions = new();
    private readonly ConcurrentDictionary<string, ConcurrentDictionary<Guid, byte>> _audience = new();
    private readonly ConcurrentDictionary<string, List<SessionVote>> _votes = new();

    /// <summary>When set, <see cref="DestroySession"/> waits for it before it removes anything.</summary>
    public volatile Task? DestroyGate;

    public Task<bool> StoreSession(Session session) => Task.FromResult(_sessions.TryAdd(session.Id, session));

    public async Task DestroySession(string sessionId)
    {
        var gate = DestroyGate;
        if (gate != null) await gate;
        _sessions.TryRemove(sessionId, out _);
        _audience.TryRemove(sessionId, out _);
        _votes.TryRemove(sessionId, out _);
    }

    public Task<Session> FetchSession(string sessionId) =>
        Task.FromResult(_sessions.TryGetValue(sessionId, out var s) ? s : null!);

    public Task<IPage<SessionVote>> FetchVotes(string sessionId, int pageSize = 1000, byte[]? pagingState = null) =>
        throw new NotSupportedException("not used by the API's endpoints");

    public Task<IEnumerable<SessionAudience>> FetchAudience(string sessionId) =>
        Task.FromResult<IEnumerable<SessionAudience>>(
            _audience.TryGetValue(sessionId, out var a)
                ? a.Keys.Select(id => new SessionAudience { SessionId = sessionId, AudienceId = id }).ToList()
                : new List<SessionAudience>());

    public Task AddAudience(string sessionId, Guid audienceId)
    {
        _audience.GetOrAdd(sessionId, _ => new()).TryAdd(audienceId, 0);
        return Task.CompletedTask;
    }

    public Task AddVote(string sessionId, Guid audienceId, string vote)
    {
        var list = _votes.GetOrAdd(sessionId, _ => new());
        lock (list) list.Add(new SessionVote { Id = Guid.NewGuid(), SessionId = sessionId, AudienceId = audienceId, Vote = vote });
        return Task.CompletedTask;
    }

    public Task<bool> IsInSession(string sessionId, Guid audienceId) =>
        Task.FromResult(_audience.TryGetValue(sessionId, out var a) && a.ContainsKey(audienceId));
}
