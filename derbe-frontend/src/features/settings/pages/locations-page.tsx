import { useQuery } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { Link } from "react-router-dom";
import { currentUserQueryOptions, locationsPageQueryOptions } from "@/api";
import { ListSearch, PageControls } from "@/components/list-controls";
import { PageHeading } from "@/components/page-heading";
import { QueryMessage } from "@/components/query-message";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { usePagedList } from "@/hooks/use-paged-list";
import { ROUTES } from "@/routes";

export function LocationsPage() {
  const list = usePagedList();
  const query = useQuery(
    locationsPageQueryOptions({ search: list.searchTerm, after: list.after }),
  );
  const { data: currentUser } = useQuery(currentUserQueryOptions());
  return (
    <>
      <PageHeading
        title="Location"
        action={
          currentUser?.role === "Admin" && (
            <Button asChild>
              <Link to={ROUTES.newLocation}>
                <Plus />
                Create Location
              </Link>
            </Button>
          )
        }
      />
      <ListSearch
        value={list.search}
        onChange={list.setSearch}
        label="Search locations"
      />
      {query.isPending || query.isError ? (
        <QueryMessage error={query.error} />
      ) : (
        <Card>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Name</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {query.data.rows.map((location) => (
                <TableRow key={location.id}>
                  <TableCell className="font-medium">{location.name}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
          {query.data.rows.length === 0 && (
            <CardContent>
              <p className="text-sm text-muted-foreground">
                {list.search
                  ? "No locations match your search."
                  : "No locations configured."}
              </p>
            </CardContent>
          )}
          <PageControls
            pageNumber={list.pageNumber}
            hasPrevious={list.hasPrevious}
            nextCursor={query.data.next_cursor}
            isLoading={query.isPlaceholderData}
            onPrevious={list.previous}
            onNext={list.next}
          />
        </Card>
      )}
    </>
  );
}
