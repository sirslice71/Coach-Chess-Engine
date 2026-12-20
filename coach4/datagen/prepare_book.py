"""Use python-chess's established PGN parser; emit legal 16-ply UCI opening lines."""
import sys
import chess
import chess.pgn

def prepare(path):
    count=0
    with open(path,encoding="utf-8-sig") as handle:
        while (game:=chess.pgn.read_game(handle)) is not None:
            if game.errors: raise ValueError(game.errors)
            if game.board().fen()!=chess.STARTING_FEN: raise ValueError("Book must use standard start positions")
            board=game.board();moves=[]
            for mv in game.mainline_moves():
                if mv not in board.legal_moves: raise ValueError("Illegal book move")
                moves.append(mv.uci());board.push(mv)
                if len(moves)==16:break
            if len(moves)!=16:raise ValueError("Every book line needs at least16 plies")
            if board.is_game_over():raise ValueError("Terminal book line")
            print(" ".join(moves));count+=1
    if not count:raise ValueError("Empty PGN book")
if __name__=="__main__":prepare(sys.argv[1])
