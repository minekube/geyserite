package com.minekube.geyserite;

/** A reason why Geyserite does not run that the owner of the server can do something about. */
final class Problem extends Exception {
    private static final long serialVersionUID = 1;

    Problem(String message) {
        super(message);
    }
}
