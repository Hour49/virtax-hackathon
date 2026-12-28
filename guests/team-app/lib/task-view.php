<?php
declare(strict_types=1);

const TASK_STATES = ['todo' => 'To do', 'doing' => 'Doing', 'review' => 'In review', 'done' => 'Done'];
const PRIORITIES = ['high' => 'High', 'normal' => 'Normal', 'low' => 'Low'];

function task_title(array $task): string
{
    return '<a class="task-title" href="/task?id=' . h($task['id']) . '">' . h($task['title']) . '</a>';
}

function state_label(string $state): string
{
    return '<span class="state ' . h($state) . '">' . h(TASK_STATES[$state] ?? $state) . '</span>';
}

function priority_label(string $priority): string
{
    return $priority === 'normal' ? '' : '<span class="priority ' . h($priority) . '">' . h(PRIORITIES[$priority] ?? $priority) . '</span>';
}

function due_label(array $task, string $now): string
{
    if ($task['due'] === null) { return ''; }
    $late = $task['state'] !== 'done' && $task['due'] < substr($now, 0, 10);
    $words = day($task['due'], $now) . ($late ? ' · late' : '');
    return '<span class="due' . ($late ? ' late' : '') . '">' . icon($late ? 'late' : 'calendar') . h($words) . '</span>';
}

// The one next step of a task: Start, To review, or Finish.
function move_button(array $task, string $action): void
{
    $steps = ['todo' => ['doing', 'Start'], 'doing' => ['review', 'To review'], 'review' => ['done', 'Finish']];
    if (!isset($steps[$task['state']])) { return; }
    [$next, $label] = $steps[$task['state']];
    form_start($action, 'move');
    hidden('task', $task['id']);
    hidden('from', $task['state']);
    hidden('state', $next);
    echo '<button class="quiet" type="submit">' . h($label) . icon('arrow') . '</button>';
    echo '</form>';
}

function task_card(array $task, Workspace $space, string $action): void
{
    echo '<li class="card" id="task-' . h($task['id']) . '">';
    echo '<h3>' . task_title($task) . '</h3>';
    echo '<p class="facts">' . priority_label($task['priority']) . due_label($task, $space->now) . '</p>';
    echo '<div class="card-foot">';
    echo '<p class="who">';
    if ($task['assignee'] !== null) { echo avatar($task['assignee'], $space->name($task['assignee']), 'small'); }
    echo '<span>' . h($space->name($task['assignee'])) . '</span>';
    echo '</p>';
    if ($space->may_work($task['team'])) { move_button($task, $action); }
    echo '</div>';
    echo '</li>';
}

function task_row(array $task, Workspace $space, string $action = ''): void
{
    $project = $space->projects()[$task['project']] ?? null;
    echo '<li class="row" id="task-' . h($task['id']) . '">';
    echo '<div class="row-main">';
    echo '<h3>' . task_title($task) . '</h3>';
    echo '<p class="facts">';
    echo state_label($task['state']) . priority_label($task['priority']) . due_label($task, $space->now);
    if ($project) { echo '<span>' . h($project['name']) . '</span>'; }
    echo '</p>';
    echo '</div>';
    if ($action !== '' && $space->may_work($task['team'])) { move_button($task, $action); }
    echo '</li>';
}

function task_list(string $title, array $tasks, Workspace $space, string $action = '', string $id = ''): void
{
    if (!$tasks) { return; }
    echo '<section class="section"' . ($id !== '' ? ' id="' . h($id) . '"' : '') . '>';
    echo '<h2>' . h($title) . '</h2>';
    echo '<ul class="rows">';
    foreach ($tasks as $task) { task_row($task, $space, $action); }
    echo '</ul>';
    echo '</section>';
}

// How far a project is: one bar, a part for each state, and the same in words.
function state_bar(array $tasks): void
{
    $counts = array_count_values(array_column($tasks, 'state'));
    $all = max(1, count($tasks));
    echo '<svg class="bar" viewBox="0 0 100 4" preserveAspectRatio="none" aria-hidden="true" focusable="false">';
    $x = 0.0;
    foreach (['done', 'review', 'doing'] as $state) {
        $width = 100 * ($counts[$state] ?? 0) / $all;
        echo '<rect class="' . $state . '" x="' . round($x, 2) . '" y="0" width="' . round($width, 2) . '" height="4"/>';
        $x += $width;
    }
    echo '</svg>';
    echo '<p class="bar-words">' . h(($counts['done'] ?? 0) . ' of ' . count($tasks) . ' done') . '</p>';
}

function project_tile(array $project, array $tasks, string $heading = 'h3'): void
{
    echo '<li class="tile ' . h(tone($project['team'])) . '" id="project-' . h($project['id']) . '">';
    echo '<' . $heading . '>';
    echo '<a href="/board?project=' . h($project['id']) . '">' . h($project['name']) . '</a>';
    echo '</' . $heading . '>';
    echo '<p>' . h($project['summary']) . '</p>';
    state_bar(array_filter($tasks, fn(array $task): bool => $task['project'] === $project['id']));
    echo '</li>';
}
