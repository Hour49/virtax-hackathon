<?php
declare(strict_types=1);
$requireLibrary('task-view');

$handler = static function (Workspace $space): string
{
    only_links();
    $tasks = $space->api->items('tasks.list');
    page_heading('Projects');
    foreach ($space->teams() as $id => $team):
        $projects = array_filter($space->projects(), fn(array $project): bool => $project['team'] === $id);
        ?>
        <section class="section" id="projects-<?= h($id) ?>">
            <h2><?= h($team['name']) ?></h2>
            <?php if ($space->is_admin($id)): ?>
            <a class="section-action" href="/new-project?team=<?= h($id) ?>">New project</a>
            <?php endif; ?>
            <?php if (!$projects) { empty_state('No projects yet', 'An admin of the team can start one.'); } ?>
            <ul class="tiles">
                <?php foreach ($projects as $project) { project_tile($project, $tasks); } ?>
            </ul>
        </section>
        <?php
    endforeach;
    return 'Projects';
};
return ['menu' => 'Projects', 'roles' => ['admin', 'member', 'guest'], 'order' => 20, 'handler' => $handler];
