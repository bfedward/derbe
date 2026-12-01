- Investigate deeper observability.
- Improve validation. Some is being done by the validator crate on dtos but there is also some validation being done by repository functions.

- sempahore for tests?

- Fix the script that sets up the Hetzner server.

- Add Playwright scripts

- Pagination? Cursoring? GraphQL??

- Reset password link on login screen

- Leave request details - show the approved leave of everybody in the same location and division.

- All leave: filter by manager, location, division. Show a key of leave type colours. Show employee avatars here.
- Team Leave: grid view and calendar view.
- Show avatars everywhere names are shown.
- Remove create buttons from locations, divisions and leave types for regular employees.
- Organisation page: make a hook with isAdminOrManager. Don't have magic strings.
- Organisation grid: filter by manager, employement type, role.

- Remove magic strings:
#[ts(export, repr(enum = name))]
pub enum EmployeeRole...

- nuqs: filter state in url?

- Do SUGGESTIONS_W5.
