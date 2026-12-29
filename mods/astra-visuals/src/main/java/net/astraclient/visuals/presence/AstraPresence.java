package net.astraclient.visuals.presence;

import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;
import java.util.Collection;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Function;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Collectors;

import net.astraclient.visuals.AstraVisuals;

/**
 * Which players on the current server play with Astra Client.
 *
 * The Astra launcher announces its own player to the Astra service while the game runs, signed
 * with the player's Mojang certificate, so nobody can mark anyone else. This class asks the
 * service once for all players in the tab list (at most 100 per request), keeps the answer per
 * player and only asks again for players who joined or whose answer is {@link #RECHECK_MS} old.
 * Players who leave are forgotten; a server switch or reconnect starts from scratch.
 *
 * Nothing is sent but the UUIDs of players on the server (they are public in the tab list);
 * offline-mode UUIDs (version 3) are never asked for, they cannot be verified.
 */
public class AstraPresence {
    public enum Status { UNKNOWN, ASTRA, NOT_ASTRA }

    private record Entry(Status status, long checkedAt) {}

    public static final String ENDPOINT = "https://astra-capes.astra-capes-worker.workers.dev/v1/presence?u=";
    static final long RECHECK_MS = 5 * 60_000;
    static final long RETRY_MS = 60_000;
    static final int BATCH = 100;
    private static final Pattern UUID_HEX = Pattern.compile("\"([0-9a-f]{32})\"");

    private final Map<UUID, Entry> known = new ConcurrentHashMap<>();
    private final Function<List<UUID>, CompletableFuture<Set<UUID>>> fetcher;
    private Object session;
    /** Bumped on every server switch; answers for an older session are dropped. */
    private volatile int generation;
    private volatile boolean inFlight;
    private volatile long nextAttempt;

    public AstraPresence() {
        this(AstraPresence::fetch);
    }

    public AstraPresence(Function<List<UUID>, CompletableFuture<Set<UUID>>> fetcher) {
        this.fetcher = fetcher;
    }

    /** Render path: a map lookup, nothing else. */
    public boolean isAstra(UUID id) {
        Entry e = id == null ? null : known.get(id);
        return e != null && e.status == Status.ASTRA;
    }

    public Status status(UUID id) {
        Entry e = known.get(id);
        return e == null ? Status.UNKNOWN : e.status;
    }

    /** Sets a status directly – for the client gametest, which has no Astra service. */
    public void remember(UUID id, Status status) {
        known.put(id, new Entry(status, System.currentTimeMillis()));
    }

    public int size() {
        return known.size();
    }

    public void clear() {
        known.clear();
        session = null;
        generation++;
        nextAttempt = 0;
    }

    /**
     * Once per second: forget players who left, ask about those not yet (or long ago) checked.
     * {@code session} is the current connection (null when not on a server); a new one means a
     * server switch or reconnect.
     */
    public void update(Object session, Collection<UUID> online, long now) {
        if (session != this.session) {
            clear();
            this.session = session;
        }
        if (session == null) {
            return;
        }
        Set<UUID> present = new HashSet<>(online);
        known.keySet().retainAll(present);
        if (inFlight || now < nextAttempt) {
            return;
        }
        List<UUID> due = present.stream()
            .filter(id -> id.version() == 4)
            .filter(id -> {
                Entry e = known.get(id);
                return e == null || now - e.checkedAt >= RECHECK_MS;
            })
            .limit(BATCH)
            .toList();
        if (due.isEmpty()) {
            return;
        }
        inFlight = true;
        int gen = generation;
        CompletableFuture<Set<UUID>> answer;
        try {
            answer = fetcher.apply(due);
        } catch (RuntimeException e) {
            answer = CompletableFuture.failedFuture(e);
        }
        answer.whenComplete((astra, error) -> {
            if (gen == generation) {
                if (error == null) {
                    for (UUID id : due) {
                        if (present.contains(id)) {
                            known.put(id, new Entry(astra.contains(id) ? Status.ASTRA : Status.NOT_ASTRA, now));
                        }
                    }
                    nextAttempt = 0;
                } else {
                    // Service unreachable: keep what we know, try again in a minute, never block the game.
                    nextAttempt = now + RETRY_MS;
                    AstraVisuals.LOG.debug("Astra presence unavailable: {}", error.toString());
                }
            }
            inFlight = false;
        });
    }

    private static final HttpClient HTTP = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(5)).build();

    private static CompletableFuture<Set<UUID>> fetch(List<UUID> ids) {
        String query = ids.stream().map(id -> id.toString().replace("-", "")).collect(Collectors.joining(","));
        HttpRequest request = HttpRequest.newBuilder(URI.create(ENDPOINT + query))
            .timeout(Duration.ofSeconds(8))
            .header("user-agent", "AstraVisuals")
            .GET()
            .build();
        return HTTP.sendAsync(request, HttpResponse.BodyHandlers.ofString()).thenApply(r -> {
            if (r.statusCode() != 200) {
                throw new IllegalStateException("HTTP " + r.statusCode());
            }
            return parse(r.body());
        });
    }

    /** {@code {"astra":["<32 hex>", ...]}} – only well-formed ids are taken. */
    static Set<UUID> parse(String body) {
        Set<UUID> out = new HashSet<>();
        int list = body.indexOf("\"astra\"");
        if (list < 0) {
            return out;
        }
        Matcher m = UUID_HEX.matcher(body.substring(list + 7));
        while (m.find()) {
            String h = m.group(1);
            out.add(new UUID(Long.parseUnsignedLong(h.substring(0, 16), 16), Long.parseUnsignedLong(h.substring(16), 16)));
        }
        return out;
    }

    /** Self-check of the parser and the cache rules; called from the client gametest. */
    public static void selfTest() {
        UUID a = UUID.fromString("f4a01da7-2d49-4134-b680-bee4b983c25b");
        UUID b = UUID.fromString("01234567-89ab-4def-8123-456789abcdef");
        UUID offline = UUID.nameUUIDFromBytes("OfflinePlayer:x".getBytes());
        check(parse("{\"astra\":[\"f4a01da72d494134b680bee4b983c25b\"]}").equals(Set.of(a)), "parse");
        check(parse("{\"error\":\"x\"}").isEmpty() && parse("{\"astra\":[\"../x\"]}").isEmpty(), "parse junk");

        List<List<UUID>> asked = new java.util.ArrayList<>();
        AstraPresence p = new AstraPresence(ids -> {
            asked.add(ids);
            return CompletableFuture.completedFuture(Set.of(a));
        });
        Object server1 = new Object(), server2 = new Object();
        p.update(server1, List.of(a, b, offline), 0);
        check(p.isAstra(a) && !p.isAstra(b) && p.status(b) == Status.NOT_ASTRA, "join: astra and normal player");
        check(p.status(offline) == Status.UNKNOWN && !asked.get(0).contains(offline), "offline uuids are not asked");
        p.update(server1, List.of(a, b), 1000);
        check(asked.size() == 1, "no second request for known players");
        p.update(server1, List.of(b), 2000);
        check(!p.isAstra(a) && p.size() == 1, "leave: badge gone");
        p.update(server1, List.of(a, b), 3000);
        check(p.isAstra(a) && asked.size() == 2 && asked.get(1).equals(List.of(a)), "rejoin: only the new player is asked");
        p.update(server1, List.of(a, b), 3000 + RECHECK_MS);
        check(asked.size() == 3 && asked.get(2).size() == 2, "recheck after five minutes");
        p.update(server2, List.of(b), 3000 + RECHECK_MS);
        check(!p.isAstra(a) && p.size() == 1, "server switch: nothing stale");
        p.update(null, List.of(), 0);
        check(p.size() == 0, "disconnect clears");

        AstraPresence down = new AstraPresence(ids -> CompletableFuture.failedFuture(new java.io.IOException("offline")));
        down.update(server1, List.of(a), 0);
        check(down.status(a) == Status.UNKNOWN && !down.isAstra(a), "service down: no badge, no crash");
        int[] calls = {0};
        AstraPresence later = new AstraPresence(ids -> {
            calls[0]++;
            return CompletableFuture.failedFuture(new java.io.IOException("offline"));
        });
        later.update(server1, List.of(a), 0);
        later.update(server1, List.of(a), 1000);
        check(calls[0] == 1, "service down: waits before retrying");
        later.update(server1, List.of(a), RETRY_MS);
        check(calls[0] == 2, "service down: retries after a minute");

        List<UUID> crowd = new java.util.ArrayList<>();
        for (int i = 0; i < 250; i++) {
            crowd.add(UUID.randomUUID());
        }
        List<List<UUID>> batches = new java.util.ArrayList<>();
        AstraPresence big = new AstraPresence(ids -> {
            batches.add(ids);
            return CompletableFuture.completedFuture(Set.of());
        });
        for (int t = 0; t < 3; t++) {
            big.update(server1, crowd, t);
        }
        check(batches.size() == 3 && batches.stream().allMatch(x -> x.size() <= BATCH) && big.size() == 250, "250 players: three requests of at most 100");
    }

    private static void check(boolean ok, String what) {
        if (!ok) {
            throw new AssertionError("AstraPresence: " + what);
        }
    }
}
