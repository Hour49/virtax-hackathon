<?php
declare(strict_types=1);

$handler = static function (Workspace $space): string
{
    $team = $space->team(query_word('team'));
    if (!$space->is_admin($team['id'])) { throw new PageError('Only an admin of the team can start a project.', 403); }
    $errors = [];
    if ($_SERVER['REQUEST_METHOD'] === 'POST') {
        check_text($errors, 'name', 'Name', 120);
        check_text($errors, 'summary', 'What it is for', 2000);
        $body = ['team' => $team['id'], 'name' => posted('name'), 'summary' => posted('summary')];
        save_or_error(fn(): array => $space->api->save('projects.create', $body), '/projects', $errors);
    }
    errors($errors);
    page_heading('New project', $team['name']);
    ?>
    <div class="panel narrow">
        <?php form_start('/new-project?team=' . $team['id']); ?>
            <?php field('name', 'Name', $errors, 'text', 120); ?>
            <?php field('summary', 'What it is for', $errors, 'textarea', 2000); ?>
            <button type="submit">Start project</button>
        </form>
    </div>
    <?php
    return 'New project';
};
return ['menu' => null, 'roles' => ['admin'], 'order' => 24, 'handler' => $handler];
