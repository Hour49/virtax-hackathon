<?php
declare(strict_types=1);
$requireLibrary('task-view');

$handler = static function (Workspace $space): string
{
    $team = $space->team(query_word('id'));
    $address = '/team?id=' . $team['id'];
    $admin = $space->is_admin($team['id']);
    $roles = ['admin' => 'Admin', 'member' => 'Member', 'guest' => 'Guest'];
    $errors = [];
    if ($_SERVER['REQUEST_METHOD'] === 'POST') {
        $body = ['id' => posted_id('member'), 'from' => posted('from'), 'role' => posted('role')];
        save_or_error(fn(): array => $space->api->save('members.role', $body), $address, $errors);
    }
    $tasks = $space->api->items('tasks.list', ['team' => $team['id']]);

    errors($errors);
    page_heading($team['name'], 'You are ' . ($team['role'] === 'admin' ? 'an admin' : 'a ' . $team['role']) . ' here', $team['purpose']);
    ?>
    <ul class="tiles">
        <?php foreach ($space->projects() as $project): ?>
        <?php if ($project['team'] !== $team['id']) { continue; } ?>
        <li class="tile <?= h(tone($team['id'])) ?>" id="project-<?= h($project['id']) ?>">
            <h2>
                <a href="/board?project=<?= h($project['id']) ?>"><?= h($project['name']) ?></a>
            </h2>
            <?php state_bar(array_filter($tasks, fn(array $task): bool => $task['project'] === $project['id'])); ?>
        </li>
        <?php endforeach; ?>
    </ul>
    <section class="section" id="members">
        <h2>Members</h2>
        <ul class="rows">
            <?php foreach ($space->members($team['id']) as $row): ?>
            <li class="row" id="member-<?= h($row['id']) ?>">
                <?= avatar($row['person']['id'], $row['person']['name']) ?>
                <div class="row-main">
                    <h3><?= h($row['person']['name']) ?></h3>
                    <p class="facts"><?= h($row['person']['title']) ?></p>
                </div>
                <?php if ($admin && $row['person']['id'] !== $space->id): ?>
                <?php form_start($address, 'inline'); ?>
                    <?php hidden('member', $row['id']); ?>
                    <?php hidden('from', $row['role']); ?>
                    <?php choices('role', 'Role of ' . $row['person']['name'], $roles, [], $row['role'], '', 'role-' . $row['id']); ?>
                    <button class="quiet" type="submit">Save role</button>
                </form>
                <?php else: ?>
                <span class="role"><?= h($roles[$row['role']] ?? $row['role']) ?></span>
                <?php endif; ?>
            </li>
            <?php endforeach; ?>
        </ul>
    </section>
    <?php
    return $team['name'];
};
return ['menu' => null, 'roles' => ['admin', 'member', 'guest'], 'order' => 60, 'handler' => $handler];
