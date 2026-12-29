<?php
declare(strict_types=1);

// Who is asking, their teams, and the people and projects in them. Each list is read once for a page, when it is needed.
final class Workspace
{
    public readonly string $id;
    public readonly string $now;
    private ?array $people = null;
    private ?array $projects = null;

    public function __construct(public readonly DataApi $api, public readonly array $me)
    {
        $this->id = $me['person']['id'];
        $this->now = $me['now'];
    }

    public function today(): string
    {
        return substr($this->now, 0, 10);
    }

    // The person's teams: id => id, name, purpose and their own role there.
    public function teams(): array
    {
        return array_column($this->me['groups'], null, 'id');
    }

    public function team(string $id): array
    {
        return $this->teams()[$id] ?? throw new PageError('This team is not one of yours.', 404);
    }

    // Their roles over all teams, such as ['admin', 'member'].
    public function roles(): array
    {
        return array_values(array_unique(array_column($this->me['groups'], 'role')));
    }

    // The teams in which this person is an admin or a member. Guests read and comment.
    public function working_teams(): array
    {
        return array_filter($this->teams(), fn(array $team): bool => $team['role'] !== 'guest');
    }

    public function may_work(string $team): bool
    {
        return isset($this->working_teams()[$team]);
    }

    public function is_admin(string $team): bool
    {
        return ($this->teams()[$team]['role'] ?? '') === 'admin';
    }

    // One row for each person in each team: id, team, person (id, name, title) and role.
    public function members(?string $team = null): array
    {
        $this->people ??= $this->api->items('people.list');
        return array_values(array_filter($this->people, fn(array $row): bool => $team === null || $row['team'] === $team));
    }

    // The people of a team who can be given a task: id => name.
    public function workers(string $team): array
    {
        $workers = array_filter($this->members($team), fn(array $row): bool => $row['role'] !== 'guest');
        $names = array_column(array_column($workers, 'person'), 'name', 'id');
        asort($names);
        return $names;
    }

    public function name(?string $person): string
    {
        if ($person === null) { return 'Nobody yet'; }
        foreach ($this->members() as $row) {
            if ($row['person']['id'] === $person) { return $row['person']['name']; }
        }
        return 'Somebody who has left';
    }

    // The projects of the person's teams: id => row.
    public function projects(): array
    {
        return $this->projects ??= array_column($this->api->items('projects.list'), null, 'id');
    }

    public function project(int $id): array
    {
        return $this->projects()[$id] ?? throw new PageError('We could not find this project in your teams.', 404);
    }

    public function task(int $id): array
    {
        $tasks = $id > 0 ? $this->api->items('tasks.list', ['id' => $id]) : [];
        return $tasks[0] ?? throw new PageError('We could not find this task in your teams.', 404);
    }
}
