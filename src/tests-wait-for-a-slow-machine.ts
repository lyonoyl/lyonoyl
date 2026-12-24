// How long `findBy…` and `waitFor` wait for the window before a test fails. What appears within a
// moment on a fast machine takes several on a slower one, or on one busy with the rest of the suite,
// and a wait that gives up first fails a test for being slow rather than wrong. A wait ends as soon
// as what it waits for holds, so a longer bound costs nothing until something is really missing.
import { configure } from "@testing-library/react";

configure({ asyncUtilTimeout: 5_000 });
