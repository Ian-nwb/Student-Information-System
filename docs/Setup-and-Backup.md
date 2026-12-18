# Setting up a school, and backups

For whoever runs the server. Each school has its own app, its own database, its own file storage and its own email account, so one school's data is never beside another's.

The database steps below were tried on PostgreSQL 16, on a copy of the sample school. The Render steps have not been tried on a live account yet.

## Set up a new school

### 1. Create the accounts

| Service | What to create | What to keep |
|---------|----------------|--------------|
| PostgreSQL host (Aiven, Neon or similar) | An empty database in the region nearest the app | The connection string, with `sslmode=require` |
| Cloudinary (optional) | One account or product environment for the school. Without it, uploads are kept in the database | Cloud name, API key, API secret |
| Gmail | An account for the school, with two-step verification and an app password | Address and app password |
| Render | A web service from this repository | The public address |

### 2. Start the app

1. Choose **Deploy to Render** at the top of the README, or in Render create a Blueprint from this repository; both read `render.yaml`. If another school already uses the Blueprint in the same Render account, create a Docker web service by hand instead, with the Dockerfile path `infra/docker/Dockerfile`, the root of the repository as the context, and the variables listed in `render.yaml`.
2. Fill in the variables. The README explains each one.
   - `APP_ENV` must be `production`. `development` lets anyone sign in without a password.
   - `JWT_SECRET` must be new for each school: `openssl rand -hex 32`.
   - `APP_URL` is the public address, with `https://` and no slash at the end. Email links use it.
   - `SEED_SUPERADMIN_EMAIL` and `SEED_SUPERADMIN_PASSWORD` make the first account.
3. Deploy. The app creates its tables when it starts.

Do not run `seed` on a school's real database. It fills it with the sample school. For a demonstration, run it on a separate, empty database.

### 3. Hand it over

1. Sign in as the Superadmin. Under **Users**, create the Owner and the Admin. Each gets a link by email to set a password. Without email, the link shows on the screen once, to send by hand.
2. Delete `SEED_SUPERADMIN_PASSWORD` from the variables. It is not needed once the account exists.
3. The Admin opens **School settings** and works down the list until nothing is missing:
   - School name, logo, colors, contact details and signatories.
   - The privacy notice, checked by the school's Data Protection Officer and approved.
   - Payment details and receipt wording.
   - The grade levels and strands the school offers, and the skills on the preschool checklist if it has one.
   - The school year, sections, subjects, schedules and fees.
4. The Registrar sets the payment due dates and the enrollment period, or imports the students the school already has.
5. HR has an accountant check the contribution and tax tables before the first payroll.
6. Test it: ask for a new password with your own email, upload the logo, and send one application from a phone.
7. Set up the daily backup below before real records go in.

## Back up

The Superadmin can also save the whole database from **System, Backup and restore**, with no tools installed: one `.gz` file with every record and the files kept in the database (files in Cloudinary stay there, and the backup keeps their links). Restoring one replaces every record at once, or changes nothing if the file is damaged or was made on another version of the system. Everyone else sees the maintenance page while it runs, and maintenance mode stays on afterwards until the Superadmin turns it off. A backup goes back only into the same version it was made on, so download a fresh one after each update.

A database host may keep its own backups. Check how many days your plan keeps, and keep a copy somewhere else as well: if the account is closed or lost, its backups go with it.

`infra/backup.sh` saves one file with the whole database. It needs `pg_dump` of the same major version as the server, or a newer one (`SELECT version();` shows the server's).

```sh
DATABASE_URL='postgres://...' sh infra/backup.sh /path/to/backups
```

It checks that the copy can be read, then deletes copies older than 30 days. `KEEP_DAYS=90` keeps them longer. To run it every day at 1 in the morning, put the connection string in a file only you can read, and add a line to `crontab -e` on a computer that stays on:

```
0 1 * * * . /home/you/school.env && sh /path/to/infra/backup.sh /path/to/backups >> /path/to/backups/log.txt 2>&1
```

where `school.env` has the one line `export DATABASE_URL='postgres://...'`.

- **The files hold personal information** of students and employees. Keep them on an encrypted disk, never in the repository or a shared folder.
- **Where the uploaded files are.** With Cloudinary, enrollment documents, receipts, photos and the logo are there, and the database only knows where each one is, so restore it with the same Cloudinary account. Without Cloudinary they are in the database and come back with the backup.
- **Keep the variables too**, in a password manager. A restored database without them cannot send email or open files.

## Restore

Always restore into a new, empty database. The old one stays as it was until the new one is checked.

1. Create an empty database on the host and copy its connection string.
2. Restore the file. It is all or nothing: if any part fails, the new database stays empty.

   ```sh
   pg_restore --no-owner --no-privileges --exit-on-error --single-transaction \
     --dbname='postgres://...the new one...' sis-20261215-010000.dump
   ```

3. Change `DATABASE_URL` of the app to the new database and deploy.
4. Sign in and check the latest payment, the last receipt number and the newest application against what the office remembers. Enter again anything recorded after the backup was made, receipts first, so no number is used twice.

Practice this once before the school opens and once a year after that. A backup nobody has restored is a guess.

## Update a school to a new version

1. Run a backup.
2. Deploy the new version. Changes to the tables run when the app starts.
3. If it does not start, read its log. To go back, restore the backup into a new database and deploy the earlier version: an older version does not start on a newer database.

Try a new version on a demonstration school first, then update the real ones outside office hours.
