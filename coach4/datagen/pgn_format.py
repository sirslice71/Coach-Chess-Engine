"""Persistent python-chess PGN formatter/indexer. One JSON request/response per line."""
import datetime,json,sys
import chess
import chess.pgn
class CompleteBuilder(chess.pgn.GameBuilder):
    def __init__(self):
        super().__init__();self.saw_result=False
    def visit_result(self,result):
        self.saw_result=True
        return super().visit_result(result)
    def result(self):
        game=super().result()
        if not self.saw_result:raise ValueError("PGN contains an unterminated game; recover its journal or inspect the file")
        return game
def handle(request):
    if request["op"]=="scan":
        keys=[];maximum=0;count=0
        with open(request["path"],encoding="utf-8-sig") as stream:
            while (game:=chess.pgn.read_game(stream,Visitor=CompleteBuilder)) is not None:
                if game.errors:raise ValueError(game.errors)
                count+=1
                try:maximum=max(maximum,int(game.headers.get("Round","0")))
                except ValueError:pass
                if "DatasetId" in game.headers and "GameId" in game.headers:
                    keys.append(game.headers["DatasetId"]+":"+game.headers["GameId"])
        return {"round":max(count,maximum),"keys":keys}
    game=chess.pgn.Game()
    game.headers.update(request["headers"])
    game.headers["Date"]=datetime.date.today().strftime("%Y.%m.%d")
    board=game.board();node=game
    assert len(request["moves"])==len(request["annotations"])
    for text,annotation in zip(request["moves"],request["annotations"]):
        move=chess.Move.from_uci(text)
        if move not in board.legal_moves:raise ValueError("Illegal PGN move: "+text)
        board.push(move);node=node.add_main_variation(move)
        node.comment="sf="+annotation["sf"]+" coach="+annotation["coach"]
    return {"text":game.accept(chess.pgn.StringExporter(headers=True,variations=False,comments=True,columns=None))+"\n\n"}
for line in sys.stdin:
    try:result={"ok":True,**handle(json.loads(line))}
    except Exception as exc:result={"ok":False,"error":str(exc)}
    print(json.dumps(result),flush=True)
