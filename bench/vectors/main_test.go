package main

import (
	"bytes"
	"os"
	"path/filepath"
	"testing"
)

func TestVectorsAreCurrent(t *testing.T) {
	want, err := os.ReadFile(filepath.Join("..", "..", "tests", "sources", file))
	if err != nil {
		t.Fatal(err)
	}
	got, err := Make(filepath.Join("..", ".."))
	if err != nil || !bytes.Equal(got, want) {
		t.Errorf("tests/sources/%s differs from what bench/vectors makes (%v): run go run ./vectors in bench/", file, err)
	}
}
